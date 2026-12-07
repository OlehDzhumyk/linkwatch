//! Stage `context`: what happened around each episode, and the session-wide lists of notices.
//!
//! [`annotate`] adds context notes to every episode: events of its interface, other Wi-Fi paths
//! that stayed up, a speed test nearby, a signal drop, a busy channel, router log lines and busy
//! LAN devices. [`notices`] builds the router log matches, the monitor gaps and the security
//! events of the report. [`annotate`] also marks an episode cut at its start by a monitor gap
//! (ADR 0011, `mark_cut_at_start`): this stage reads the events and the coverage.

use super::super::accs::{LinkAcc, Parts, RadioAcc};
use super::super::*;
use super::episodes::Tracked;
use super::windows::*;

/// A signal this far below the interface median (dB) is a drop worth a note.
/// Engineering estimate: about the step between "good" and "fair" Wi-Fi.
const SIGNAL_DROP_DB: f64 = 8.0;
/// A busy channel needs this many points above the median (and at least [`BUSY_MIN_PCT`]) for a note.
/// Engineering estimate: a short burst of other traffic is normal; this much is interference.
const BUSY_JUMP_PCT: f64 = 25.0;
/// A busy channel below this share never gets a note.
const BUSY_MIN_PCT: f64 = 60.0;
/// LAN devices active near an episode need this many more than the median (and [`LAN_JUMP_RATIO`] times).
/// Engineering estimate: a few devices more or less is the normal wobble of a home LAN.
const LAN_JUMP_ABS: f64 = 5.0;
const LAN_JUMP_RATIO: f64 = 1.5;
/// A LAN median needs at least this many samples.
/// Engineering estimate: fewer samples are one scan, not a baseline.
const LAN_BASELINE_MIN_SAMPLES: usize = 4;
/// A named monitor gap ends at most this far (s) from the first tick of a path after it: the
/// `start` event comes just before the first tick, a suspend event in the tick that sees the jump.
/// Engineering estimate: 5 ticks of 1 s, room for a slow first probe round and for a suspend
/// event that comes one tick late, and still short, so a path that is first seen later saw its
/// outage begin. Task 0337 found no real data for it: the one committed restart
/// (`upgrade-v0.13.0`) puts the first tick 0.12 s after the `start`, but its synthetic generator
/// sets that delay, and no golden session has a suspend.
const RUN_START_SLACK_S: i64 = 5;

/// One gap in which the monitor did not measure, as [`notices`] lists it (`limits::named_gap`):
/// the time of the event that ends it and its length.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MonitorGap {
    end: DateTime<Utc>,
    secs: f64,
}

impl MonitorGap {
    /// The last line before the gap.
    fn begin(&self) -> DateTime<Utc> {
        self.end - Duration::milliseconds((self.secs * 1000.0).round() as i64)
    }

    /// `start` can be the first tick of a path after the gap: it is not before the gap begins,
    /// and it is within [`RUN_START_SLACK_S`] of the gap end (ADR 0011, rule 2). The caller also
    /// checks that no tick of the path came between.
    fn may_end_at(&self, start: DateTime<Utc>) -> bool {
        let slack = Duration::seconds(RUN_START_SLACK_S);
        self.begin().max(self.end - slack) <= start && start <= self.end + slack
    }
}

/// Everything outside the episodes that the notes need.
pub(in crate::analyze) struct ContextInput<'a> {
    /// Time-sorted events.
    pub events: &'a [(DateTime<Utc>, EventKind)],
    /// Link and coverage of every path, and its signal and channel readings.
    pub links: Parts<'a, LinkAcc>,
    pub radios: Parts<'a, RadioAcc>,
    pub speedtests: &'a [(DateTime<Utc>, String)],
    pub router_log: &'a [RouterLine],
    pub lan_samples: &'a [(DateTime<Utc>, LanSample)],
    /// Context window around an episode (s).
    pub context_s: i64,
    /// The session's time zone ([`Opts::tz`]): the times in the notes are in it.
    pub tz: FixedOffset,
}

/// Session-wide lists for the report.
#[derive(Debug, Default)]
pub(in crate::analyze) struct Notices {
    pub router_log_matches: Vec<String>,
    pub monitor_gaps: Vec<String>,
    pub security_events: Vec<String>,
    /// The time of the last DHCP server change ([`is_dhcp_server_change`]).
    pub last_dhcp_server_change: Option<DateTime<Utc>>,
}

/// The usual Wi-Fi levels of one interface over the session: the signal and busy notes compare
/// the episode window with them. The same for every episode, so computed once.
#[derive(Debug, Clone, Copy, Default)]
struct WifiBaseline {
    /// Median signal (dBm).
    signal: Option<f64>,
    /// Median channel busy share (%).
    busy: Option<f64>,
}

impl WifiBaseline {
    fn of(a: &RadioAcc) -> Self {
        Self { signal: median(a.signal.iter().map(|(_, s)| f64::from(*s))), busy: median(a.busy.iter().map(|(_, b)| *b)) }
    }
}

/// Session-wide data the notes compare with, computed once in [`annotate`].
struct Baselines<'a> {
    lan: Option<f64>,
    wifi: BTreeMap<&'a str, WifiBaseline>,
    /// The episode spans of each interface ([`bad_spans`]).
    bad: BTreeMap<&'a str, Vec<Span>>,
}

/// The episode spans of each interface, sorted and merged where they overlap, so that
/// [`overlapping`] finds the ones near an episode with two binary searches.
fn bad_spans(episodes: &[Tracked]) -> BTreeMap<&str, Vec<Span>> {
    let mut by_if: BTreeMap<&str, Vec<Span>> = BTreeMap::new();
    for (e, _) in episodes {
        by_if.entry(e.iface.as_str()).or_default().push((e.start, e.end));
    }
    for spans in by_if.values_mut() {
        spans.sort_unstable();
        let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
        for &(s, e) in spans.iter() {
            match merged.last_mut() {
                Some(last) if s < last.1 => last.1 = last.1.max(e),
                _ => merged.push((s, e)),
            }
        }
        *spans = merged;
    }
    by_if
}

/// Add the context notes to every episode.
pub(in crate::analyze) fn annotate(episodes: &mut [Tracked], inp: &ContextInput) {
    let base = Baselines {
        lan: lan_baseline(inp.lan_samples),
        wifi: inp.radios.iter().map(|(n, a)| (*n, WifiBaseline::of(a))).collect(),
        bad: bad_spans(episodes),
    };
    let notes: Vec<Vec<Msg>> = episodes.iter().map(|(ep, _)| episode_notes(ep, inp, &base)).collect();
    for ((ep, _), list) in episodes.iter_mut().zip(notes) {
        for m in list {
            ep.note(m);
        }
    }
    let gaps = named_gaps(inp.events);
    for (ep, _) in episodes.iter_mut() {
        if let Some(secs) = inp.links.get(ep.iface.as_str()).and_then(|l| gap_before(ep, &l.coverage, &gaps)) {
            mark_cut_at_start(ep, secs);
        }
    }
}

/// The gaps that [`notices`] lists as the monitor not measuring.
fn named_gaps(events: &[(DateTime<Utc>, EventKind)]) -> Vec<MonitorGap> {
    events.iter().filter_map(|(t, ev)| limits::named_gap(ev).map(|secs| MonitorGap { end: *t, secs })).collect()
}

/// The length of the latest named gap right before `ep`, when `ep` starts at the first tick of
/// its path after it (ADR 0011, rule 2): [`MonitorGap::may_end_at`], and no coverage span of the
/// path starts between the gap begin and the episode (such a span is a tick after the gap).
/// A short gap does not split the coverage (`ingest::record_coverage` joins spans up to
/// `merge_gap_s` apart); then only the slack shows the first tick.
fn gap_before(ep: &Episode, coverage: &[(DateTime<Utc>, DateTime<Utc>)], gaps: &[MonitorGap]) -> Option<f64> {
    let fits = |g: &MonitorGap| g.may_end_at(ep.start) && !span_starts_in(coverage, g.begin(), ep.start);
    gaps.iter().rev().find(|g| fits(g)).map(|g| g.secs)
}

/// Whether a span of the sorted `coverage` starts in `(from, to)`. A span that starts at `from`
/// (the gap begin: the last line before the gap) is a tick before the gap, not after it (task
/// 0337); a span that starts at `to` is the episode itself.
fn span_starts_in(coverage: &[(DateTime<Utc>, DateTime<Utc>)], from: DateTime<Utc>, to: DateTime<Utc>) -> bool {
    let i = coverage.partition_point(|s| s.0 <= from);
    coverage.get(i).is_some_and(|s| s.0 < to)
}

/// ADR 0011: the real start and the first state of an episode cut by a monitor gap are not
/// known, and its layer verdict reads that first state. The finding keeps its attribution and
/// gets the blind and at most medium confidence. An observer finding stays as it is (as in
/// `attribution::apply_masking`).
fn mark_cut_at_start(ep: &mut Episode, gap_s: f64) {
    let f = &mut ep.finding;
    if f.attribution.is_observer() {
        return;
    }
    f.blinded.push(attribution::Blind {
        element: attribution::Element::Timing,
        by: attribution::BlindCause::MonitorGap,
        msg: crate::msg!(
            "b_monitor_gap_start",
            "The monitor did not run for {secs} s before this outage: its real start and its first state are not known.",
            secs = format!("{gap_s:.0}")
        ),
    });
    f.confidence = f.confidence.min(attribution::Confidence::Medium);
}

/// Median number of active LAN devices over the session, when there are enough samples.
fn lan_baseline(samples: &[(DateTime<Utc>, LanSample)]) -> Option<f64> {
    (samples.len() >= LAN_BASELINE_MIN_SAMPLES).then(|| median(samples.iter().map(|(_, l)| f64::from(l.arp_alive)))).flatten()
}

/// The notes for one episode.
fn episode_notes(ep: &Episode, inp: &ContextInput, base: &Baselines) -> Vec<Msg> {
    let mut out = Vec::new();
    let w0 = ep.start - Duration::seconds(inp.context_s);
    let w1 = ep.end + Duration::seconds(inp.context_s);
    for (t, ev) in in_window(inp.events, w0, w1) {
        out.extend(event_note(ep, *t, ev, inp.tz));
    }
    if ep.role == IfaceRole::Wifi {
        out.extend(other_wifi_notes(ep, &base.bad, &inp.links, &inp.radios));
    }
    if inp.speedtests.iter().any(|(t, _)| *t >= w0 - Duration::seconds(SPEEDTEST_LEAD_S) && *t <= w1) {
        out.push(crate::msg!("c_speedtest", "speed test running nearby"));
    }
    if let (Some(a), Some(b)) = (inp.radios.get(ep.iface.as_str()), base.wifi.get(ep.iface.as_str())) {
        out.extend(signal_note(a, b.signal, w0, w1));
        out.extend(busy_note(a, b.busy, w0, w1));
    }
    for r in inp.router_log.iter().filter(|r| router_log_near(r.ts, w0, w1)) {
        out.push(crate::msg!("c_router_log", "router log: {prio} {line}", prio = r.priority, line = r.text));
    }
    out.extend(lan_note(ep, inp.lan_samples, base.lan));
    out
}

/// The note for one event near the episode; `None` when the event is not about it.
fn event_note(ep: &Episode, t: DateTime<Utc>, ev: &EventKind, tz: FixedOffset) -> Option<Msg> {
    let at = t.with_timezone(&tz).format("%H:%M:%S").to_string();
    match ev {
        EventKind::Roam { iface, from_bssid, to_bssid, .. } if *iface == ep.iface => Some(crate::msg!(
            "c_roam",
            "{at} roamed {from} → {to}",
            at = at,
            from = from_bssid.as_deref().unwrap_or("?"),
            to = to_bssid.as_deref().unwrap_or("?")
        )),
        EventKind::Reconnect { iface, .. } if *iface == ep.iface => {
            Some(crate::msg!("c_reconnect", "{at} Wi-Fi re-associated to the same AP", at = at))
        }
        EventKind::WifiDisconnect { iface, reason_code, reason, by_ap, timed_out, .. } if *iface == ep.iface => {
            let code = reason_code.map_or_else(|| "?".into(), |c| c.to_string());
            let reason = reason.as_deref().unwrap_or("unknown");
            Some(match (*by_ap, *timed_out) {
                (Some(true), _) => {
                    crate::msg!("c_disc_ap", "{at} Wi-Fi disconnect (reason {code} {reason}, by AP)", at = at, code = code, reason = reason)
                }
                (Some(false), _) => crate::msg!(
                    "c_disc_client",
                    "{at} Wi-Fi disconnect (reason {code} {reason}, by client)",
                    at = at,
                    code = code,
                    reason = reason
                ),
                (None, true) => crate::msg!(
                    "c_disc_timeout",
                    "{at} Wi-Fi disconnect (reason {code} {reason}, timed out)",
                    at = at,
                    code = code,
                    reason = reason
                ),
                (None, false) => crate::msg!(
                    "c_disc_unknown",
                    "{at} Wi-Fi disconnect (reason {code} {reason}, unknown initiator)",
                    at = at,
                    code = code,
                    reason = reason
                ),
            })
        }
        EventKind::ChannelChange { iface, from_mhz, to_mhz, .. } if *iface == ep.iface => Some(crate::msg!(
            "c_channel",
            "{at} channel changed {from} → {to} MHz",
            at = at,
            from = from_mhz.map_or_else(|| "?".into(), |f| f.to_string()),
            to = to_mhz.map_or_else(|| "?".into(), |f| f.to_string())
        )),
        EventKind::LinkChange { iface, from, to } if *iface == ep.iface => Some(crate::msg!(
            "c_link",
            "{at} link change: carrier {c1}→{c2}, ip {ip1}→{ip2}",
            at = at,
            c1 = from.carrier,
            c2 = to.carrier,
            ip1 = from.ipv4.map_or("-".into(), |a| a.to_string()),
            ip2 = to.ipv4.map_or("-".into(), |a| a.to_string())
        )),
        EventKind::SuspendGap { secs } => {
            Some(crate::msg!("c_suspend", "{at} monitor host suspended {s}s", at = at, s = format!("{secs:.0}")))
        }
        EventKind::ClockJump { wall_delta_s, .. } => {
            Some(crate::msg!("c_clock", "{at} clock jump {s}s", at = at, s = format!("{wall_delta_s:.0}")))
        }
        EventKind::HostAlert { alert, detail, .. } => {
            Some(crate::msg!("c_host", "{at} host alert ({alert}): {detail}", at = at, alert = alert.as_str(), detail = detail))
        }
        _ => None,
    }
}

/// Other Wi-Fi interfaces that had link and did not fail while this one did. `bad` holds the
/// episode spans of each interface.
fn other_wifi_notes(ep: &Episode, bad: &BTreeMap<&str, Vec<Span>>, links: &Parts<LinkAcc>, radios: &Parts<RadioAcc>) -> Vec<Msg> {
    let mut out = Vec::new();
    for (other_if, oa) in links {
        if *other_if != ep.iface
            && oa.role == Some(IfaceRole::Wifi)
            && oa.ticks > 0
            && overlapping(&oa.no_link, (ep.start, ep.end), |(s, e, _)| (*s, *e)).next().is_none()
            && bad.get(other_if).is_none_or(|spans| overlapping(spans, (ep.start, ep.end), |sp| *sp).next().is_none())
        {
            let bands: Vec<String> = radios.get(other_if).map(|r| r.bands.keys().cloned().collect()).unwrap_or_default();
            let b = if bands.is_empty() { "unknown band".to_string() } else { bands.join("/") };
            out.push(crate::msg!("c_other_wifi", "other Wi-Fi {other} ({band}) was OK", other = other_if, band = b));
        }
    }
    out
}

/// The signal fell well below its usual level (`base`, the session median) around the episode.
fn signal_note(a: &RadioAcc, base: Option<f64>, w0: DateTime<Utc>, w1: DateTime<Utc>) -> Option<Msg> {
    let (Some(min), Some(base)) = (in_window(&a.signal, w0, w1).iter().map(|(_, s)| *s).min(), base) else { return None };
    (f64::from(min) < base - SIGNAL_DROP_DB)
        .then(|| crate::msg!("c_signal", "signal dropped to {min} dBm (usual {base})", min = min, base = format!("{base:.0}")))
}

/// The channel was much busier than usual (`base`, the session median) around the episode.
fn busy_note(a: &RadioAcc, base: Option<f64>, w0: DateTime<Utc>, w1: DateTime<Utc>) -> Option<Msg> {
    let mx = in_window(&a.busy, w0, w1).iter().map(|(_, b)| *b).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
    let (Some(mx), Some(base)) = (mx, base) else { return None };
    (mx > (base + BUSY_JUMP_PCT).max(BUSY_MIN_PCT))
        .then(|| crate::msg!("c_busy", "channel busy {mx}% (usual {base}%)", mx = format!("{mx:.0}"), base = format!("{base:.0}")))
}

/// More LAN devices than usual were active around the episode.
fn lan_note(ep: &Episode, samples: &[(DateTime<Utc>, LanSample)], lan_med: Option<f64>) -> Option<Msg> {
    let base = lan_med?;
    let (_, l) = samples
        .iter()
        .filter(|(t, _)| *t >= ep.start - Duration::seconds(LAN_WINDOW_S) && *t <= ep.end + Duration::seconds(LAN_WINDOW_S))
        .max_by_key(|(_, l)| l.arp_alive)?;
    (f64::from(l.arp_alive) >= (base + LAN_JUMP_ABS).max(base * LAN_JUMP_RATIO))
        .then(|| crate::msg!("c_lan", "LAN devices active: {n} (usual {base})", n = l.arp_alive, base = format!("{base:.0}")))
}

/// Router log lines vs episodes, monitor gaps (restarts, suspend) and security events.
pub(in crate::analyze) fn notices(
    episodes: &[Tracked],
    events: &[(DateTime<Utc>, EventKind)],
    router_log: &[RouterLine],
    tz: FixedOffset,
) -> Notices {
    let mut out = Notices { router_log_matches: router_log_matches(episodes, router_log, tz), ..Default::default() };
    let day = |t: &DateTime<Utc>| t.with_timezone(&tz).format("%m-%d %H:%M");
    for (t, ev) in events {
        match ev {
            EventKind::Start { .. } | EventKind::SuspendGap { .. } => {
                if let Some(g) = limits::named_gap(ev) {
                    let what = if matches!(ev, EventKind::Start { .. }) { "monitor was not running for" } else { "host suspended" };
                    out.monitor_gaps.push(format!("{} {what} {g:.0}s", day(t)));
                }
            }
            EventKind::TaskRestart { task, error } => out.monitor_gaps.push(format!("{} task {task} restarted: {error}", day(t))),
            EventKind::DroppedRecords { count } => out.monitor_gaps.push(format!("{} {count} records dropped", day(t))),
            EventKind::Security { detector, severity, iface, detail } => {
                if is_dhcp_server_change(detector, detail) {
                    out.last_dhcp_server_change = out.last_dhcp_server_change.max(Some(*t));
                }
                let who = iface.as_deref().unwrap_or("-");
                out.security_events
                    .push(format!("{} [{severity}] {detector} ({who}): {detail}", t.with_timezone(&tz).format("%m-%d %H:%M:%S")));
            }
            _ => {}
        }
    }
    out
}

/// A security event of a changed DHCP server. The detector `rogue_gateway`
/// (`lw_security::SecurityMonitor::check_gateway_dhcp`) also reports a changed default gateway IP,
/// which is no DHCP evidence; only its detail text tells them apart, in new and old sessions.
fn is_dhcp_server_change(detector: &str, detail: &str) -> bool {
    detector == "rogue_gateway" && detail.starts_with("DHCP server changed")
}

fn router_log_matches(episodes: &[Tracked], router_log: &[RouterLine], tz: FixedOffset) -> Vec<String> {
    router_log
        .iter()
        .map(|r| {
            let hit = episodes.iter().map(|(e, _)| e).find(|e| router_log_near(r.ts, e.start, e.end));
            format!(
                "{} {} {} -> {}",
                r.ts.with_timezone(&tz).format("%m-%d %H:%M:%S"),
                r.priority,
                r.text,
                match hit {
                    Some(e) => format!("matches {} episode at {}", e.iface, e.start.with_timezone(&tz).format("%H:%M:%S")),
                    None => "no outage seen by linkwatch".into(),
                }
            )
        })
        .collect()
}

#[cfg(test)]
#[path = "context_tests.rs"]
mod tests;
