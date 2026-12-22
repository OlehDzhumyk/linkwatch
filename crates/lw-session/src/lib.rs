//! The one loader that turns a session folder into results (docs/ARCHITECTURE.md §3.2, P1).
//!
//! `linkwatch analyze`, `compare`, `support-report`, the web report, the web compare and the web
//! support pack all call [`load`]. The same session gives the same report on every surface.
//! Surfaces keep their own formatting; they hold no loading code. The result type,
//! [`SessionResult`], is a plain value of the core (`analyze`), so `compare` needs no loader.

//!
//! The root of the crate `lw-session` (ADR 0007): a service above the core and the
//! store. It imports no surface and no extension.
#![deny(unreachable_pub)]

// The crate under the name it had as a module of the root crate, and the old paths of the
// crates below it: `crate::session::..`, `crate::analyze::..`, `crate::model::..`.
extern crate self as session;
#[cfg(test)]
use lw_core::verdict;
use lw_core::{analyze, classify};
use lw_model as model;
use lw_model::msg;
use lw_store as store;

use crate::analyze::RouterLine;
pub use crate::analyze::SessionResult;
use crate::model::{Envelope, NetworkFingerprint, Record, SessionMeta, Stream, known_mac};
use acc::Acc;
use seed::HopSeed;
use std::path::{Path, PathBuf};

mod acc;
mod by_time;
mod cap;
pub use cap::Capped;
mod live;
pub use live::LiveSession;
mod restart_gap;
pub use restart_gap::cut_start_gaps;
mod kept;
pub mod limits;
mod seed;
pub mod window;
// Task 0326 round 2c (ADR 0013 D6).
pub mod daily;
mod daily_canary;
mod readiness;
pub mod windowed;

#[cfg(test)]
pub(crate) mod analysis_tests;
#[cfg(test)]
mod live_tests;
#[cfg(test)]
mod tests;

/// Options for [`load`].
#[derive(Debug, Clone, Default)]
pub struct LoadOpts {
    /// Recompute the path state of every sample with the current classifier, instead of using the
    /// state recorded at the time (`linkwatch analyze --reclassify`, see `analyze::reclassify`).
    pub reclassify: bool,
    /// Cable-modem event log lines to match with outages (see `analyze::parse_router_log`).
    pub router_log: Vec<RouterLine>,
    /// Most lines read from each stream by [`load`]. `None` reads everything (the CLI).
    ///
    /// The web sets this limit to keep one request inside the memory and time budget of a small
    /// device. A stream that is longer than the limit is cut: the newest lines are analysed and
    /// the oldest are left out (`cap`). The report says so in `monitor_gaps` and in a finding
    /// (`f_lines_cut`). The ISP hop rule still sees the lines left out (`seed`).
    /// [`LiveSession`] reads only new lines, so it has no limit and ignores this.
    pub max_lines: Option<usize>,
}

/// Reads the session in `dir` and analyses it.
///
/// Samples and events come in time order (`by_time`); the other streams are used as sets.
/// Malformed lines are skipped and counted in `report.monitor_gaps`. Fails only when `dir` is
/// not a directory.
pub fn load(dir: &Path, opts: &LoadOpts) -> anyhow::Result<SessionResult> {
    let mut acc = Acc::new(dir, opts)?;
    let (mut samples, mut events) = (Reader::open(dir, Stream::Samples, opts), Reader::open(dir, Stream::Events, opts));
    let mut seed = HopSeed::new(dir, samples.it.dropped() > 0 || events.it.dropped() > 0);
    seed.left_out(dir, &mut samples.it, &mut |e| acc.seed_hop(e));
    for env in by_time::ByTime::new(samples.by_ref(), events.by_ref()) {
        if matches!(env.rec, Record::Sample(_)) {
            seed.notes_before(&env, &mut |e| acc.seed_hop(e));
        }
        acc.push(env);
    }
    samples.done(&mut acc, opts);
    events.done(&mut acc, opts);
    for st in Stream::ALL.into_iter().filter(|s| !matches!(s, Stream::Samples | Stream::Events)) {
        let mut it = Reader::open(dir, st, opts);
        it.by_ref().for_each(|env| acc.push(env));
        it.done(&mut acc, opts);
    }
    Ok(acc.result(opts))
}

/// One stream of [`load`], with the time of its first line for the note of a cut.
struct Reader {
    stream: Stream,
    it: cap::Capped,
    first_ts: Option<chrono::DateTime<chrono::Utc>>,
}

impl Reader {
    fn open(dir: &Path, stream: Stream, opts: &LoadOpts) -> Self {
        Self { stream, it: cap::Capped::open(dir, stream, opts.max_lines, None), first_ts: None }
    }

    /// Counts the skipped lines and notes a cut at the line limit.
    fn done(self, acc: &mut Acc, opts: &LoadOpts) {
        acc.skipped += self.it.skipped();
        acc.newer += self.it.newer();
        if let (dropped @ 1.., Some(max)) = (self.it.dropped(), opts.max_lines) {
            tracing::warn!(
                "session {}: stream {:?} is longer than {max} lines; the oldest {dropped} are left out",
                store::session_id::stamp_of(&acc.id),
                self.stream
            );
            acc.note_cut(self.stream, dropped, max, self.first_ts);
        }
    }
}

impl Iterator for Reader {
    type Item = Envelope;

    fn next(&mut self) -> Option<Self::Item> {
        let env = self.it.next()?;
        self.first_ts.get_or_insert(env.ts);
        Some(env)
    }
}

fn format_session_label(id: &str, meta: Option<&SessionMeta>) -> String {
    let Some(m) = meta else {
        return id.to_string();
    };
    match (&m.point, &m.label) {
        (Some(p), Some(l)) => format!("{p} ({l})"),
        (Some(p), None) => p.clone(),
        (None, Some(l)) => format!("{l} ({})", m.host),
        (None, None) => format!("{} ({id})", m.host),
    }
}

fn merge_fingerprint(dst: &mut NetworkFingerprint, src: &NetworkFingerprint) {
    if dst.gateway_ip.is_none() {
        dst.gateway_ip = src.gateway_ip;
    }
    // The result shows no MAC that names no router, also from an old `meta.json` (task 0648).
    dst.gateway_mac = known_mac(dst.gateway_mac.take()).or_else(|| known_mac(src.gateway_mac.clone()));
    if dst.subnet.is_none() {
        dst.subnet = src.subnet.clone();
    }
    if dst.isp_hop.is_none() {
        dst.isp_hop = src.isp_hop;
    }
    for b in &src.bssids {
        if !dst.bssids.iter().any(|x| x.eq_ignore_ascii_case(b)) {
            dst.bssids.push(b.to_ascii_lowercase());
        }
    }
}

/// Task 0422: the counter records add evidence and change no result, for this reader and for one
/// that does not know them.
#[cfg(test)]
mod counters_tests {
    use super::analysis_tests::golden_tests::snapshot;
    use super::*;
    use crate::model::*;
    use crate::store::synth::{self, SynthSession};
    use chrono::{DateTime, Duration, TimeZone, Utc};

    fn at(second: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 3, 1, 21, 0, 0).unwrap() + Duration::seconds(second)
    }

    fn sample(iface: &str, role: IfaceRole, bad: bool) -> Record {
        let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
        let s = serde_json::json!({
            "iface": iface, "role": role, "link": link, "net": {"ok": if bad { 0 } else { 3 }, "of": 3},
            "gw": {"ok": !bad}, "rx_delta": 0, "tx_delta": 0, "speedtest_active": false,
            "state": if bad { PathState::LanDown } else { PathState::Ok },
        });
        Record::Sample(serde_json::from_value(s).unwrap())
    }

    /// Ten minutes of two paths with one Wi-Fi outage; `counters` adds a record each 10 s.
    fn session(data: &Path, name: &str, counters: bool) -> std::path::PathBuf {
        let mut s = SynthSession::create(data, &synth::meta(name, at(0)), at(0)).unwrap();
        for second in 0..600 {
            let mut records =
                vec![sample("wlo1", IfaceRole::Wifi, (200..260).contains(&second)), sample("eth0", IfaceRole::Ethernet, false)];
            if counters && second % 10 == 0 {
                let link = LinkCounters { iface: "wlo1".into(), carrier_changes: Some(2), ..Default::default() };
                let host = HostCounters { softnet_dropped: Some(9), oom_kills: Some(1), ..Default::default() };
                // Task 0424: the sentinel states and a device event are evidence too.
                let host = HostCounters { vpn_active: Some(true), core_throttles: Some(3), ..host };
                let usb = UeventEvent::new(UeventAction::Remove, Some(UeventSubsystem::Usb), None);
                records.push(Record::Event(EventKind::Uevent(usb)));
                records.push(Record::Counters(RunCounters { secs: Some(10.0), links: vec![link], host, not_seen: Vec::new() }));
            }
            s.write(at(second), records);
        }
        let dir = s.dir().to_path_buf();
        s.finish().unwrap();
        dir
    }

    fn report(dir: &Path) -> serde_json::Value {
        snapshot(&load(dir, &LoadOpts::default()).unwrap().report)
    }

    #[test]
    fn counter_records_change_no_result_also_for_a_reader_that_does_not_know_them() {
        let data = tempfile::tempdir().unwrap();
        let without = report(&session(data.path(), "without", false));
        let dir = session(data.path(), "with", true);
        assert_eq!(report(&dir), without, "this reader");
        // What an older version sees: a record type that it does not know.
        let file = dir.join(store::stream_file_name(Stream::Host, at(0).date_naive()));
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.matches(r#""type":"counters""#).count(), 60);
        std::fs::write(&file, text.replace(r#""type":"counters""#, r#""type":"counters_unknown_here""#)).unwrap();
        let read: Vec<Record> = store::read::iter(&dir, Stream::Host).map(|e| e.rec).collect();
        assert_eq!(read, vec![Record::Unknown; 60]);
        assert_eq!(report(&dir), without, "an older reader");
    }
}

pub mod evidence;

/// The dir that a session argument names: a path to a dir, else a session id under `data_dir`.
/// An argument that can be no id ([`can_be_id`]) and is no dir comes back as it is.
/// The one rule of the CLI commands and the evidence readers (review 0427b r1 f5).
pub fn session_path(data_dir: &Path, name: &str) -> PathBuf {
    path_or_id(data_dir, name, Path::is_dir)
}

/// [`session_path`] with the question "is it a dir" as an argument (`access::Probe`).
fn path_or_id(data_dir: &Path, name: &str, is_dir: fn(&Path) -> bool) -> PathBuf {
    let p = Path::new(name);
    if is_dir(p) || !can_be_id(p) { p.to_path_buf() } else { data_dir.join(name) }
}

/// Can `p` name a folder inside the data folder? An empty path and `.` name the data folder itself,
/// and `..` can leave it: a report on that folder would be an empty report (task 0608).
fn can_be_id(p: &Path) -> bool {
    use std::path::Component::{Normal, ParentDir};
    p.components().any(|c| matches!(c, Normal(_))) && !p.components().any(|c| c == ParentDir)
}

// Task 0524: "permission denied" is not "not found".
pub mod access;
#[cfg(test)]
mod window_tests;
#[cfg(test)]
mod windowed_tests;
// Task 0429: the statistics view and the digest read the daily summaries only.
pub mod stats;
