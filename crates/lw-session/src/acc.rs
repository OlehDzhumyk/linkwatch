//! What one pass over the lines of a session collects (shared by [`super::load`] and
//! [`super::LiveSession`], so both give the same result by construction).
//!
//! The analyzer takes envelopes in any interleaving of the streams that keeps the ordering rule
//! of `analyze::hop::event_first` between samples and events. The facts that
//! this file collects (network fingerprint, gaps, clock state) do depend on the order in which two
//! streams meet, so each fact is kept per source stream and combined in the fixed order of
//! `Stream::ALL` when the result is built. A full load merges samples and events by time and then
//! reads the other streams one after the other; a live session reads all of them a little at a
//! time, events first (only the hop notes and `start` wait for their samples). Both end in the
//! same state.

use super::kept::Kept;
use super::restart_gap::RunEnds;
use super::{LoadOpts, SessionResult, format_session_label, merge_fingerprint};
use crate::analyze::{self, Analyzer};
use crate::classify;
use crate::model::{Envelope, EventKind, Msg, NetworkFingerprint, Record, SessionMeta, Stream, subnet_cidr};
use crate::readiness::Runs;
use crate::store;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use std::path::Path;

type Gap = (DateTime<Utc>, DateTime<Utc>);

/// Facts that come from the sample stream.
#[derive(Default)]
struct FromSamples {
    gateway_ip: Option<std::net::Ipv4Addr>,
    subnet: Option<String>,
    first_active: Option<DateTime<Utc>>,
    last_active: Option<DateTime<Utc>>,
    gaps: Vec<Gap>,
}

/// Facts that come from the event stream.
#[derive(Default)]
struct FromEvents {
    /// Fingerprints of `NetworkInfo` events, merged in order (first value wins).
    network: NetworkFingerprint,
    clock_jumps: usize,
    gaps: Vec<Gap>,
    end: Ending,
}

/// How the last run of the session ended, for the line of a network change (task 0442). Each fact
/// keeps its newest time, because a live session can push a held `start` after the events that follow it.
#[derive(Default)]
struct Ending {
    last_start: Option<DateTime<Utc>>,
    /// The newest `network_change`: its time and path.
    change: Option<(DateTime<Utc>, String)>,
    /// The newest `stop`: its time and whether the reason was a network change.
    stop: Option<(DateTime<Utc>, bool)>,
}

/// A time in a finding: date, minute and zone of the session (task 0136).
fn local_time(t: DateTime<Utc>, tz: chrono::FixedOffset) -> String {
    format!("{} {}", t.with_timezone(&tz).format("%Y-%m-%d %H:%M"), crate::analyze::zone_label(tz))
}

impl Ending {
    fn take(&mut self, ts: DateTime<Utc>, ev: &EventKind) {
        match ev {
            EventKind::Start { .. } => self.last_start = self.last_start.max(Some(ts)),
            EventKind::NetworkChange(c) if self.change.as_ref().is_none_or(|(t, _)| ts >= *t) => {
                self.change = Some((ts, c.iface.clone()));
            }
            EventKind::Stop { reason } if self.stop.is_none_or(|(t, _)| ts >= t) => {
                self.stop = Some((ts, reason == "network_changed"));
            }
            _ => {}
        }
    }

    /// The finding, when a network change ended the session and no later start continued it.
    fn network_changed(&self, tz: chrono::FixedOffset) -> Option<Msg> {
        let (stopped, true) = self.stop? else { return None };
        let (at, iface) = self.change.as_ref()?;
        if self.last_start.is_some_and(|started| started > stopped) {
            return None;
        }
        Some(crate::msg!(
            "f_network_changed",
            "The session ended: path {iface} joined another network at {at}.",
            iface = iface,
            at = local_time(*at, tz),
        ))
    }
}

pub(super) struct Acc {
    pub(super) id: String,
    pub(super) label: String,
    pub(super) meta: Option<SessionMeta>,
    analyzer: Analyzer,
    reclassifier: Option<analyze::reclassify::Reclassifier>,
    gap_thresh_s: f64,
    tick: Duration,
    from_ts: Option<DateTime<Utc>>,
    to_ts: Option<DateTime<Utc>>,
    samples: FromSamples,
    events: FromEvents,
    /// BSSIDs the Wi-Fi stream saw, lower case, in order of first sight.
    wifi_bssids: Vec<String>,
    /// From the host stream, and `false` from `meta.json` (task 0544).
    clock_synced: Option<bool>,
    /// `meta.json` said synchronized, written by a version that reads the NTP state
    /// ([`reads_ntp_state`]). It counts only without a host sample.
    meta_clock_synced: bool,
    /// A host sample was read: its clock reading (also "unknown") decides over `meta.json`.
    host_seen: bool,
    /// Malformed lines and unreadable files, counted by the readers.
    pub(super) skipped: u64,
    /// Lines of a newer format version, counted by the readers (`Unread::Newer`).
    pub(super) newer: u64,
    /// Envelopes taken.
    pub(super) count: usize,
    /// Streams that were cut at the line limit (see `cap`), one message each.
    cuts: Vec<Msg>,
    /// Cuts the gap of a restart to the last line before it (`restart_gap`).
    run_ends: RunEnds,
    /// The start of the kept data and the last retention event (`kept`).
    kept: Kept,
    /// The `Start` and `Readiness` events, for `Report.readiness` (task 0461).
    runs: Runs,
}

/// The last version whose writer put `clock_synced: true` in `meta.json` for any running NTP
/// daemon, also one that could not be asked (task 0544, review 0544 f2). Its `true` is no evidence.
const LAST_DAEMON_ONLY_CLOCK_WRITER: (u32, u32, u32) = (1, 1, 1);

/// Whether the writer `version` of `meta.json` ("1.2.0", "1.2.0-dev") read the NTP state for
/// `clock_synced`. An unreadable version did not.
fn reads_ntp_state(version: &str) -> bool {
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let mut parts = core.split('.').map(|p| p.parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten(), parts.next().flatten()) {
        (Some(a), Some(b), Some(c)) => (a, b, c) > LAST_DAEMON_ONLY_CLOCK_WRITER,
        _ => false,
    }
}

impl Acc {
    pub(super) fn new(dir: &Path, opts: &LoadOpts) -> anyhow::Result<Self> {
        Self::from_day(dir, opts, None)
    }

    /// [`Acc::new`] for a reader that reads the day files from `from_day` on (the analysis window).
    pub(super) fn from_day(dir: &Path, opts: &LoadOpts, from_day: Option<NaiveDate>) -> anyhow::Result<Self> {
        anyhow::ensure!(dir.is_dir(), "session directory not found: {}", store::session_id::journal_dir(dir));
        let meta: Option<SessionMeta> = store::read::read_json_file(&dir.join(store::META_FILE));
        let id = meta
            .as_ref()
            .map(|m| m.session.clone())
            .or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "session".into());
        let label = format_session_label(&id, meta.as_ref());
        let analyzer_opts = analyze::Opts::for_session(meta.as_ref());
        let gap_thresh_s = (analyzer_opts.tick_s * 5.0).max(15.0);
        let tick = Duration::milliseconds((analyzer_opts.tick_s * 1000.0) as i64);
        let kept = Kept::new(dir, from_day, meta.as_ref());
        Ok(Self {
            clock_synced: meta.as_ref().and_then(|m| m.clock_synced).filter(|s| !s),
            meta_clock_synced: meta.as_ref().is_some_and(|m| m.clock_synced == Some(true) && reads_ntp_state(&m.version)),
            host_seen: false,
            reclassifier: opts.reclassify.then(|| analyze::reclassify::Reclassifier::for_session(meta.as_ref())),
            analyzer: Analyzer::new(analyzer_opts),
            id,
            label,
            meta,
            gap_thresh_s,
            tick,
            from_ts: None,
            to_ts: None,
            samples: FromSamples::default(),
            events: FromEvents::default(),
            wifi_bssids: Vec::new(),
            skipped: 0,
            newer: 0,
            count: 0,
            cuts: Vec::new(),
            run_ends: RunEnds::default(),
            kept,
            runs: Runs::default(),
        })
    }

    /// Takes one envelope for the ISP hop rule only: a line that the line cap left out, or a
    /// note (see `seed`). Call it before the [`Acc::push`] of the sample it precedes.
    pub(super) fn seed_hop(&mut self, env: &Envelope) {
        self.analyzer.seed_hop(env);
        if let Some(rc) = self.reclassifier.as_mut() {
            rc.seed_hop(env);
        }
    }

    /// Takes the next envelope of any stream. Within one stream the envelopes must come in file
    /// order; the streams may be mixed in any way that keeps the rule of the module doc.
    pub(super) fn push(&mut self, mut env: Envelope) {
        if let Some(start) = self.kept.start_before_first() {
            self.analyzer.push(&start);
        }
        self.kept.take(&env);
        self.runs.push(&env);
        self.count += 1;
        if let Some(rc) = self.reclassifier.as_mut() {
            rc.apply(&mut env);
        }
        self.run_ends.take(&mut env);
        self.from_ts = Some(self.from_ts.map_or(env.ts, |f| f.min(env.ts)));
        self.to_ts = Some(self.to_ts.map_or(env.ts, |t| t.max(env.ts)));
        if let Record::Event(ev) = &env.rec {
            self.events.end.take(env.ts, ev);
        }
        match &env.rec {
            Record::Event(EventKind::NetworkInfo { fingerprint }) => merge_fingerprint(&mut self.events.network, fingerprint),
            Record::Event(EventKind::ClockJump { .. }) => self.events.clock_jumps += 1,
            Record::Event(ev @ (EventKind::Start { .. } | EventKind::SuspendGap { .. })) => {
                if let Some(g) = analyze::limits::named_gap(ev) {
                    let start = env.ts - Duration::milliseconds((g * 1000.0).round() as i64);
                    self.events.gaps.push((start, env.ts));
                }
            }
            Record::Sample(s) => {
                let sa = &mut self.samples;
                // An unread link names no network: a later tick can.
                if let Some(l) = &s.link {
                    sa.gateway_ip = sa.gateway_ip.or(l.gateway);
                    if sa.subnet.is_none() {
                        sa.subnet = l.ipv4.zip(l.prefix_len).map(|(ip, p)| subnet_cidr(ip.into(), p));
                    }
                }
                if !classify::is_no_link(s.role, s.state) {
                    let ts = env.sample_time();
                    sa.first_active = Some(sa.first_active.map_or(ts, |p| p.min(ts)));
                    if let Some(prev) = sa.last_active {
                        if ts > prev && (ts - prev).num_milliseconds() as f64 / 1000.0 > self.gap_thresh_s {
                            sa.gaps.push((prev + self.tick, ts));
                        }
                        sa.last_active = Some(prev.max(ts));
                    } else {
                        sa.last_active = Some(ts);
                    }
                }
            }
            Record::Wifi(w) => {
                if w.connected
                    && let Some(ref b) = w.bssid
                {
                    let b_lc = b.to_ascii_lowercase();
                    if !self.wifi_bssids.contains(&b_lc) {
                        self.wifi_bssids.push(b_lc);
                    }
                }
            }
            Record::Host(h) => {
                self.host_seen = true;
                if h.clock_synced == Some(false) {
                    self.clock_synced = Some(false);
                } else if h.clock_synced == Some(true) && self.clock_synced.is_none() {
                    self.clock_synced = Some(true);
                }
            }
            _ => {}
        }
        self.analyzer.push(&env);
    }

    /// Notes that `stream` was cut at the line limit: `dropped` oldest lines were left out, and the
    /// analysis starts at `from`. The report says so (`result`).
    pub(super) fn note_cut(&mut self, stream: Stream, dropped: usize, limit: usize, from: Option<DateTime<Utc>>) {
        let tz = crate::analyze::session_tz(self.meta.as_ref());
        let from = from.map_or_else(|| "-".to_string(), |t| local_time(t, tz));
        self.cuts.push(crate::msg!(
            "f_lines_cut",
            "The {stream} data is longer than the limit of {limit} lines: the oldest {dropped} lines were left out. This report starts at {from}.",
            stream = stream.name(),
            limit = limit,
            dropped = dropped,
            from = from,
        ));
    }

    /// The result for everything pushed so far. Can be called again after more pushes.
    pub(super) fn result(&mut self, opts: &LoadOpts) -> SessionResult {
        // Order of `Stream::ALL`: samples, events, Wi-Fi.
        let mut network = self.meta.as_ref().and_then(|m| m.network.clone()).unwrap_or_default();
        if network.gateway_ip.is_none() {
            network.gateway_ip = self.samples.gateway_ip;
        }
        if network.subnet.is_none() {
            network.subnet = self.samples.subnet.clone();
        }
        merge_fingerprint(&mut network, &self.events.network);
        for b in &self.wifi_bssids {
            if !network.bssids.iter().any(|x| x.eq_ignore_ascii_case(b)) {
                network.bssids.push(b.clone());
            }
        }
        // By the time of the event: a live session pushes a held `start` after the events of its refresh.
        self.events.gaps.sort_by_key(|g| g.1);
        let mut gaps: Vec<Gap> = self.samples.gaps.iter().chain(&self.events.gaps).copied().collect();
        if let (Some(f), Some(t), Some(fa), Some(la)) = (self.from_ts, self.to_ts, self.samples.first_active, self.samples.last_active) {
            if (fa - f).num_milliseconds() as f64 / 1000.0 > self.gap_thresh_s {
                gaps.push((f, fa));
            }
            let la_end = la + self.tick;
            if (t - la_end).num_milliseconds() as f64 / 1000.0 > self.gap_thresh_s {
                gaps.push((la_end, t));
            }
        }
        let mut report = self.analyzer.report(&opts.router_log);
        if self.skipped > 0 {
            report.monitor_gaps.push(format!("{} malformed lines skipped while reading", self.skipped));
        }
        if self.newer > 0 {
            report.monitor_gaps.push(format!("{} lines of a newer session format skipped: a newer linkwatch reads them", self.newer));
        }
        for m in &self.cuts {
            report.monitor_gaps.push(m.text.clone());
            report.findings.push(m.text.clone());
            report.findings_msg.push(m.clone());
        }
        if let Some(m) = self.events.end.network_changed(analyze::session_tz(self.meta.as_ref())) {
            report.findings.push(m.text.clone());
            report.findings_msg.push(m);
        }
        self.kept.apply(&mut report, analyze::session_tz(self.meta.as_ref()));
        report.readiness = self.from_ts.zip(self.to_ts).and_then(|(f, t)| self.runs.over(f, t));
        SessionResult {
            id: self.id.clone(),
            label: self.label.clone(),
            meta: self.meta.clone(),
            network,
            clock_synced: self.clock_synced.or((self.meta_clock_synced && !self.host_seen).then_some(true)),
            clock_jumps: self.events.clock_jumps,
            gaps,
            report,
        }
    }
}

#[cfg(test)]
mod clock_tests {
    use crate::{LoadOpts, load};
    use lw_model::{Envelope, HostSample, Record};

    /// Task 0544 (review 0541 f3, review 0544 f2): `meta.json` `clock_synced: true` from a writer
    /// that saw only a running NTP daemon (1.1.1 and older) does not make the session synchronized.
    /// A host reading decides; `false` from either source stays (as before).
    #[test]
    fn a_meta_clock_without_a_host_reading_is_not_synchronized() {
        // (case, meta version, meta clock_synced, host readings, expected)
        type Row<'a> = (&'a str, &'a str, Option<bool>, &'a [Option<bool>], Option<bool>);
        let rows: [Row; 10] = [
            ("silent chrony, meta from a running daemon", "1.1.0", Some(true), &[None, None], None),
            ("meta synced by a writer before 0544, no host stream", "1.1.0", Some(true), &[], None),
            ("meta synced by 1.1.1 (last daemon-only writer), no host stream", "1.1.1", Some(true), &[], None),
            ("meta synced by the 0544 writer, no host stream", "1.2.0", Some(true), &[], Some(true)),
            ("meta synced by a pre-release of the 0544 writer, no host stream", "1.2.0-dev", Some(true), &[], Some(true)),
            ("meta synced, host synced", "1.1.0", Some(true), &[Some(true)], Some(true)),
            ("no meta key, host synced", "1.1.0", None, &[Some(true)], Some(true)),
            ("meta synced, one host reading unsynced", "1.2.0", Some(true), &[Some(true), Some(false)], Some(false)),
            ("meta unsynced, host synced", "1.1.0", Some(false), &[Some(true)], Some(false)),
            ("no meta key, host unreadable", "1.1.0", None, &[None], None),
        ];
        for (case, version, meta_clock, readings, want) in rows {
            let d = tempfile::tempdir().unwrap();
            let clock = meta_clock.map_or(String::new(), |c| format!(r#","clock_synced":{c}"#));
            let meta = format!(
                r#"{{"v":1,"session":"S1","started":"2026-01-15T10:00:00.000Z","host":"h1","version":"{version}","config":{{}}{clock}}}"#
            );
            std::fs::write(d.path().join("meta.json"), meta).unwrap();
            let lines: Vec<String> = readings
                .iter()
                .enumerate()
                .map(|(i, &clock_synced)| {
                    let ts = chrono::DateTime::from_timestamp(1_768_471_200 + i as i64 * 10, 0).unwrap();
                    let rec = Record::Host(HostSample { clock_synced, ..Default::default() });
                    serde_json::to_string(&Envelope { v: 1, run: "r".into(), seq: i as u64, ts, mono_ns: 0, rec }).unwrap()
                })
                .collect();
            if !lines.is_empty() {
                std::fs::write(d.path().join("host-20260115.jsonl"), lines.join("\n") + "\n").unwrap();
            }
            let r = load(d.path(), &LoadOpts::default()).unwrap();
            assert_eq!(r.clock_synced, want, "{case}");
        }
    }
}
