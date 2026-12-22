//! Per-tick counters of stage `ingest`: coverage, ticks without link, own traffic, stalls, RTTs
//! and Wi-Fi bands.

use super::super::accs::{LinkAcc, RadioAcc};
use super::super::engine::{IfAcc, is_evening, minute};
use super::super::limits::tick_floor;
use super::super::{DnsServerCount, Opts};
use crate::analyze::accs::OwnRun;
use crate::classify::{LossWindow, OwnActivity, ScanTail, TickClass, is_bad, is_blind};
use crate::model::{IfaceRole, PathState, Sample};
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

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

/// Counts one tick with link at `ts` as measured, or as without a result (`class`, task 0470),
/// and extends the coverage of the path by it. A tick within `gap_s` of the last span extends it;
/// a longer pause starts a new span. The coverage holds also the ticks without a result: whether such
/// a path is a witness for another one is in [`super::super::witness::Witness`].
pub(super) fn record_coverage(a: &mut IfAcc, ts: DateTime<Utc>, tick: Duration, gap_s: i64, class: TickClass) {
    if class == TickClass::NoResult {
        a.link.no_result_ticks += 1;
    } else {
        a.link.ticks += 1;
    }
    match a.link.coverage.last_mut() {
        Some(span) if (ts - span.1).num_seconds() <= gap_s => span.1 = span.1.max(ts + tick),
        _ => a.link.coverage.push((ts, ts + tick)),
    }
}

/// The monitor's own activity in this tick of the path, and the loss window of its run. Fed on
/// every tick, as in the live classifier, so both see the same scan tail; a new run starts a new
/// tail and an empty loss window of `window_ticks` ticks ([`LossWindow`]), as there.
pub(super) fn own_activity<'a>(
    a: &'a mut IfAcc,
    run: &str,
    ts: DateTime<Utc>,
    s: &Sample,
    window_ticks: u32,
) -> (OwnActivity, &'a mut LossWindow) {
    if a.own.run.as_ref().is_some_and(|r| r.id != run) {
        a.own.run = None;
    }
    let r = a.own.run.get_or_insert_with(|| OwnRun {
        id: run.to_string(),
        scan_tail: ScanTail::default(),
        loss_window: LossWindow::new(window_ticks),
    });
    (r.scan_tail.feed(s, ts), &mut r.loss_window)
}

/// Counts the DNS query of the tick `s` for the server that it asked (task 0370). An answer always
/// counts. A lost query counts only when the path reached the internet in the tick (a good state,
/// or `dns_down`): below that, and in a blind tick (`is_blind`), the loss says nothing about the
/// server. It does not count either during our own load or on a late host (`discounted`), as in the
/// classifier's DNS memory.
pub(super) fn record_dns(servers: &mut BTreeMap<Ipv4Addr, DnsServerCount>, s: &Sample, discounted: bool) {
    let reached = (!is_bad(s.state) || s.state == PathState::DnsDown) && !is_blind(s);
    let Some(d) = s.dns.as_ref().filter(|d| d.ok || (reached && !discounted)) else { return };
    let Some(server) = d.server else { return };
    let count = servers.entry(server).or_default();
    count.queries += 1;
    count.answers += u64::from(d.ok);
}

/// The bytes of the tick `s` in both directions; `None`: not known, because one of them was not read.
fn tick_bytes(s: &Sample) -> Option<u64> {
    s.rx_delta.zip(s.tx_delta).map(|(rx, tx)| rx.saturating_add(tx))
}

/// Whether the tick `s` carries the host's own heavy traffic (outside our speed test).
/// `interval_s` is the time that the deltas of `s` cover.
///
/// Bytes that were not read (`None`) are not 0 bytes: the packets decide alone, and without them too
/// the tick is not known as heavy, so no failure gets the blame of our own load.
pub(super) fn is_heavy(s: &Sample, interval_s: f64, opts: &Opts) -> bool {
    let secs = tick_floor(interval_s);
    !s.speedtest_active
        && (tick_bytes(s).is_some_and(|b| b as f64 * 8.0 / secs >= opts.self_traffic_bps)
            || s.pkt_delta.is_some_and(|p| p as f64 / secs >= opts.self_traffic_pps))
}

/// The load of this host on the air in one tick of a Wi-Fi path (task 0636): its traffic, our speed
/// test, and a scan of any program (`Sample::scan_active`). A cable puts nothing on the air.
pub(super) fn record_own_air(a: &mut RadioAcc, ts: DateTime<Utc>, s: &Sample, interval_s: f64, own: OwnActivity) {
    if s.role == IfaceRole::Wifi {
        a.channel.own.feed(ts, s, interval_s, own.any());
    }
}

/// The host's own load on this interface: counts a heavy tick (`heavy`, [`is_heavy`]) and
/// returns true when this tick or one within the merge gap before it was heavy. The previous
/// ticks count: a path that just failed carries no bytes, but the load caused it. The counts are a
/// share of the measured ticks, so a tick without a result (`measured` false) is not in them.
pub(super) fn record_self_traffic(a: &mut IfAcc, ts: DateTime<Utc>, (heavy, measured): (bool, bool), opts: &Opts) -> bool {
    if heavy {
        a.own.self_traffic_ticks += u64::from(measured);
        a.own.evening_self_ticks += u64::from(measured && is_evening(ts, opts.tz));
        a.own.last_self_traffic = Some(ts);
    }
    heavy || a.own.last_self_traffic.is_some_and(|l| (ts - l).num_seconds() <= opts.merge_gap_s)
}

/// Stalls: the path answers, but so late that users notice a freeze. Ticks within the merge gap
/// are one stall. A stall during the host's own traffic is counted apart. Ticks of our own speed
/// test, scan or scan tail and ticks on which the host was late (`own_or_late`: overrun, so the
/// RTT includes its own freeze, or right after a long tick) and bad ticks are never stalls. A blind
/// tick is none either: the internet did not answer.
pub(super) fn record_stall(a: &mut IfAcc, ts: DateTime<Utc>, s: &Sample, own_or_late: bool, self_traffic: bool, opts: &Opts) {
    let gw_slow = s.gw.as_ref().and_then(|g| g.rtt_ms).is_some_and(|r| r > opts.stall_gw_ms);
    let net_slow = s.net.rtt_ms.is_some_and(|r| r > opts.stall_net_ms);
    if own_or_late || is_bad(s.state) || is_blind(s) || !(gw_slow || net_slow) {
        return;
    }
    if a.stall.last_stall.is_none_or(|l| (ts - l).num_seconds() > opts.merge_gap_s) {
        if self_traffic {
            a.stall.self_traffic_stalls += 1;
        } else {
            a.stall.stalls += 1;
            a.stall.stall_events.push((ts, tick_bytes(s)));
        }
    }
    a.stall.last_stall = Some(ts);
}

/// RTTs of a tick during our own speed test (latency under load).
pub(super) fn record_loaded_rtt(a: &mut IfAcc, s: &Sample) {
    if let Some(r) = s.gw.as_ref().and_then(|g| g.rtt_ms) {
        a.rtt.loaded_gw.push(r);
    }
    if let Some(r) = s.net.rtt_ms {
        a.rtt.loaded_net.push(r);
    }
}

/// Counts one tick of a Wi-Fi band: measured ticks, bad ticks, idle RTTs (not of a tick on which the
/// host was late) and the channel.
pub(super) fn record_band(a: &mut IfAcc, (band, freq): (&str, u32), s: &Sample, bad: bool, load: super::TickLoad) {
    let ba = a.radio.bands.entry(band.to_string()).or_default();
    ba.ticks += u64::from(load.measured);
    if bad {
        ba.bad_ticks += 1;
    }
    if !s.speedtest_active && !load.host_late {
        if let Some(r) = s.gw.as_ref().and_then(|g| g.rtt_ms) {
            ba.gw.push(r);
        }
        if let Some(r) = s.net.rtt_ms {
            ba.net.push(r);
        }
    }
    if let Some(ch) = crate::model::freq_to_channel(freq) {
        ba.channels.insert(ch);
    }
}

/// Records the idle RTTs of one tick (the caller skips ticks of our own speed test and ticks on
/// which the host was late).
/// Each value is counted once, in the list of its hour (`rtt_counts::RttCounts`); the overall,
/// evening and off-peak percentiles read those lists together (`stages::iface_report`). The minute
/// buckets keep raw values only for the newest minute (`minutes::MinuteRtts`).
pub(super) fn record_rtt(a: &mut IfAcc, ts: DateTime<Utc>, hour: usize, s: &Sample) {
    let gw = s.gw.as_ref().and_then(|g| g.rtt_ms);
    let net = s.net.rtt_ms;
    if let Some(r) = gw {
        a.rtt.hour_gw[hour].push(r);
    }
    if let Some(r) = net {
        a.rtt.hour_net[hour].push(r);
    }
    a.rtt.minutes.push(minute(ts), gw, net);
}
