//! Per-sample accumulation helpers of the analyzer (`engine::Analyzer::sample`): RTT samples per
//! band, per hour and per minute, coverage spans and stalls.

use super::Opts;
use super::engine::{IfAcc, minute};
use crate::classify::is_bad;
use crate::model::Sample;
use chrono::{DateTime, Duration, Utc};

/// Extends the coverage of the path by one tick with link at `ts`. A tick within `gap_s` of the
/// last span extends it; a longer pause starts a new span.
pub(super) fn record_coverage(a: &mut IfAcc, ts: DateTime<Utc>, tick: Duration, gap_s: i64) {
    match a.coverage.last_mut() {
        Some(span) if (ts - span.1).num_seconds() <= gap_s => span.1 = span.1.max(ts + tick),
        _ => a.coverage.push((ts, ts + tick)),
    }
}

/// Stalls: the path answers, but so late that users notice a freeze. Ticks within the merge gap
/// are one stall. A stall during the host's own traffic is counted apart; ticks of our own speed
/// test or scan and bad ticks are never stalls.
pub(super) fn record_stall(a: &mut IfAcc, ts: DateTime<Utc>, s: &Sample, self_traffic: bool, opts: &Opts) {
    let gw_slow = s.gw.as_ref().and_then(|g| g.rtt_ms).is_some_and(|r| r > opts.stall_gw_ms);
    let net_slow = s.net.rtt_ms.is_some_and(|r| r > opts.stall_net_ms);
    if s.speedtest_active || s.scan_active || is_bad(s.state) || !(gw_slow || net_slow) {
        return;
    }
    if a.last_stall.is_none_or(|l| (ts - l).num_seconds() > opts.merge_gap_s) {
        if self_traffic {
            a.self_traffic_stalls += 1;
        } else {
            a.stalls += 1;
            a.stall_events.push((ts, s.rx_delta.saturating_add(s.tx_delta)));
        }
    }
    a.last_stall = Some(ts);
}

/// RTTs of a tick during our own speed test (latency under load).
pub(super) fn record_loaded_rtt(a: &mut IfAcc, s: &Sample) {
    if let Some(r) = s.gw.as_ref().and_then(|g| g.rtt_ms) {
        a.loaded_gw.push(r as f32);
    }
    if let Some(r) = s.net.rtt_ms {
        a.loaded_net.push(r as f32);
    }
}

/// Counts one tick of a Wi-Fi band: ticks, bad ticks, idle RTTs and the channel.
pub(super) fn record_band(a: &mut IfAcc, band: &str, s: &Sample, bad: bool, freq: Option<u32>) {
    let ba = a.bands.entry(band.to_string()).or_default();
    ba.ticks += 1;
    if bad {
        ba.bad_ticks += 1;
    }
    if !s.speedtest_active {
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

/// Records the idle RTTs of one tick (the caller skips ticks of our own speed test).
/// Each value is kept once, in the per-hour list; the overall, evening and off-peak percentiles
/// pool those lists when the report is built (`stages::iface_report`). The minute buckets keep
/// raw values only for the newest minute (`minutes::MinuteRtts`).
pub(super) fn record_rtt(a: &mut IfAcc, ts: DateTime<Utc>, hour: usize, s: &Sample) {
    let gw = s.gw.as_ref().and_then(|g| g.rtt_ms);
    let net = s.net.rtt_ms;
    if let Some(r) = gw {
        a.hour_gw[hour].push(r as f32);
    }
    if let Some(r) = net {
        a.hour_net[hour].push(r as f32);
    }
    a.minutes.push(minute(ts), gw, net);
}
