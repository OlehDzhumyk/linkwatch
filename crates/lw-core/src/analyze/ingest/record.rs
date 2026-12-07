//! Per-tick counters of stage `ingest`: coverage, ticks without link, own traffic, stalls, RTTs
//! and Wi-Fi bands.

use super::super::Opts;
use super::super::accs::{LinkAcc, OwnLoadAcc};
use super::super::engine::{IfAcc, is_evening, minute};
use crate::classify::{OwnActivity, ScanTail, is_bad};
use crate::model::{PathState, Sample};
use chrono::{DateTime, Duration, Utc};

/// Counts a tick without link at `ts` and adds it to the spans without link of the path. A tick
/// within `gap_s` of the last span of the same run extends it. The live loop knows the carrier of
/// its own run only, so a new run starts a new span: else its carrier (`None` at first) would
/// replace the carrier of the old run, and the path would lose its part in the verdict of an
/// earlier episode (task 0324). The spans stay sorted and apart, as `windows::overlapping` needs.
pub(super) fn record_no_link(a: &mut LinkAcc, run: &str, ts: DateTime<Utc>, tick: Duration, gap_s: i64, linked_in_run: bool) {
    a.no_link_ticks += 1;
    let last = a.last_carrier.filter(|_| linked_in_run);
    let same_run = a.no_link_run.as_deref() == Some(run);
    let start = match a.no_link.last_mut() {
        // The end never goes back: after a clock step back, `ts + tick` is before it.
        Some(iv) if same_run && (ts - iv.1).num_seconds() <= gap_s => {
            (iv.1, iv.2) = (iv.1.max(ts + tick), last);
            return;
        }
        // A new run after a clock step back: a span of its own would break the order. A tick in
        // the time of the last span gives it the carrier of the new run, as before task 0324: two
        // runs at the same time cannot both keep theirs. A tick before it changes nothing.
        Some(iv) if ts + tick <= iv.1 => {
            if ts + tick > iv.0 {
                iv.2 = last;
            }
            return;
        }
        // A new run within the gap starts where the last span ended: no time between them looks
        // linked (`coverage` bridges the gap), and a restart within one tick does not overlap.
        Some(iv) if (ts - iv.1).num_seconds() <= gap_s => iv.1,
        _ => ts,
    };
    a.no_link.push((start, ts + tick, last));
    a.no_link_run = Some(run.to_string());
}

/// Extends the coverage of the path by one tick with link at `ts`. A tick within `gap_s` of the
/// last span extends it; a longer pause starts a new span.
pub(super) fn record_coverage(a: &mut IfAcc, ts: DateTime<Utc>, tick: Duration, gap_s: i64) {
    match a.link.coverage.last_mut() {
        Some(span) if (ts - span.1).num_seconds() <= gap_s => span.1 = span.1.max(ts + tick),
        _ => a.link.coverage.push((ts, ts + tick)),
    }
}

/// The monitor's own activity in this tick of the path. Fed on every tick, as in the live
/// classifier, so both see the same scan tail; a new run starts a new tail and an empty loss
/// window ([`step_loss_window`]), as there.
pub(super) fn own_activity(a: &mut IfAcc, run: &str, ts: DateTime<Utc>, s: &Sample) -> OwnActivity {
    if a.own.scan_tail_run != run {
        a.own.scan_tail = ScanTail::default();
        a.own.scan_tail_run = run.to_string();
        // A new run starts the classifier with an empty loss window (task 0358).
        a.own.ticks_since_self_traffic = None;
        a.own.gw_seen = false;
    }
    a.own.scan_tail.feed(s, ts)
}

/// Whether the tick `s` carries the host's own heavy traffic (outside our speed test).
/// `interval_s` is the time that the deltas of `s` cover.
pub(super) fn is_heavy(s: &Sample, interval_s: f64, opts: &Opts) -> bool {
    let secs = interval_s.max(0.2);
    !s.speedtest_active
        && (s.rx_delta.saturating_add(s.tx_delta) as f64 * 8.0 / secs >= opts.self_traffic_bps
            || s.pkt_delta.is_some_and(|p| p as f64 / secs >= opts.self_traffic_pps))
}

/// The host's own load on this interface: counts a heavy tick (`heavy`, [`is_heavy`]) and
/// returns true when this tick or one within the merge gap before it was heavy. The previous
/// ticks count: a path that just failed carries no bytes, but the load caused it.
pub(super) fn record_self_traffic(a: &mut IfAcc, ts: DateTime<Utc>, heavy: bool, opts: &Opts) -> bool {
    if heavy {
        a.own.self_traffic_ticks += 1;
        a.own.evening_self_ticks += u64::from(is_evening(ts, opts.tz));
        a.own.last_self_traffic = Some(ts);
    }
    heavy || a.own.last_self_traffic.is_some_and(|l| (ts - l).num_seconds() <= opts.merge_gap_s)
}

/// Steps the copy of the classifier's loss window by the tick `s` and returns true while a heavy
/// own-traffic tick with loss is in it (task 0358, ANALYSIS-MAP D5). The classifier keeps such a
/// tick in its window (`classify::PathClassifier::note_window`), so a short burst with partial
/// loss keeps the path `degraded` for one window after it: those ticks are no network evidence.
///
/// The copy holds the same ticks as the window: every tick enters it except a late one
/// (`host_late`), and it holds `window_ticks` ticks. Only a heavy tick that the window counts
/// (state `ok` or `degraded`, not our own activity `own_tick`) and that lost a probe the window can
/// count ([`crate::classify::window_loss`]) can make the path `degraded`, so only such a tick starts
/// the count again. The router answer is tracked over the run, as in the classifier (`gw_seen`).
pub(super) fn step_loss_window(
    o: &mut OwnLoadAcc,
    s: &Sample,
    heavy: bool,
    (own_tick, host_late): (bool, bool),
    window_ticks: u32,
) -> bool {
    o.gw_seen |= s.gw.as_ref().is_some_and(|g| g.ok);
    if !host_late {
        let counted = matches!(s.state, PathState::Ok | PathState::Degraded) && !own_tick;
        let lost = crate::classify::window_loss(s, o.gw_seen);
        o.ticks_since_self_traffic =
            if heavy && counted && lost { Some(0) } else { o.ticks_since_self_traffic.map(|n| n.saturating_add(1)) };
    }
    o.ticks_since_self_traffic.is_some_and(|n| n < window_ticks)
}

/// Stalls: the path answers, but so late that users notice a freeze. Ticks within the merge gap
/// are one stall. A stall during the host's own traffic is counted apart. Ticks of our own speed
/// test, scan or scan tail and ticks on which the host was late (`own_or_late`: overrun, so the
/// RTT includes its own freeze, or right after a long tick) and bad ticks are never stalls.
pub(super) fn record_stall(a: &mut IfAcc, ts: DateTime<Utc>, s: &Sample, own_or_late: bool, self_traffic: bool, opts: &Opts) {
    let gw_slow = s.gw.as_ref().and_then(|g| g.rtt_ms).is_some_and(|r| r > opts.stall_gw_ms);
    let net_slow = s.net.rtt_ms.is_some_and(|r| r > opts.stall_net_ms);
    if own_or_late || is_bad(s.state) || !(gw_slow || net_slow) {
        return;
    }
    if a.stall.last_stall.is_none_or(|l| (ts - l).num_seconds() > opts.merge_gap_s) {
        if self_traffic {
            a.stall.self_traffic_stalls += 1;
        } else {
            a.stall.stalls += 1;
            a.stall.stall_events.push((ts, s.rx_delta.saturating_add(s.tx_delta)));
        }
    }
    a.stall.last_stall = Some(ts);
}

/// RTTs of a tick during our own speed test (latency under load).
pub(super) fn record_loaded_rtt(a: &mut IfAcc, s: &Sample) {
    if let Some(r) = s.gw.as_ref().and_then(|g| g.rtt_ms) {
        a.rtt.loaded_gw.push(r as f32);
    }
    if let Some(r) = s.net.rtt_ms {
        a.rtt.loaded_net.push(r as f32);
    }
}

/// Counts one tick of a Wi-Fi band: ticks, bad ticks, idle RTTs (not of a tick on which the host
/// was late, `host_late`) and the channel.
pub(super) fn record_band(a: &mut IfAcc, band: &str, s: &Sample, bad: bool, host_late: bool, freq: Option<u32>) {
    let ba = a.radio.bands.entry(band.to_string()).or_default();
    ba.ticks += 1;
    if bad {
        ba.bad_ticks += 1;
    }
    if !s.speedtest_active && !host_late {
        if let Some(r) = s.gw.as_ref().and_then(|g| g.rtt_ms) {
            ba.gw.push(r as f32);
        }
        if let Some(r) = s.net.rtt_ms {
            ba.net.push(r as f32);
        }
    }
    if let Some(ch) = freq.and_then(crate::model::freq_to_channel) {
        ba.channels.insert(ch);
    }
}

/// Records the idle RTTs of one tick (the caller skips ticks of our own speed test and ticks on
/// which the host was late).
/// Each value is kept once, in the per-hour list; the overall, evening and off-peak percentiles
/// pool those lists when the report is built (`stages::iface_report`). The minute buckets keep
/// raw values only for the newest minute (`minutes::MinuteRtts`).
pub(super) fn record_rtt(a: &mut IfAcc, ts: DateTime<Utc>, hour: usize, s: &Sample) {
    let gw = s.gw.as_ref().and_then(|g| g.rtt_ms);
    let net = s.net.rtt_ms;
    if let Some(r) = gw {
        a.rtt.hour_gw[hour].push(r as f32);
    }
    if let Some(r) = net {
        a.rtt.hour_net[hour].push(r as f32);
    }
    a.rtt.minutes.push(minute(ts), gw, net);
}
