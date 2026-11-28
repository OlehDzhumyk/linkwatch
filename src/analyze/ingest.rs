//! Per-sample accumulation helpers of the analyzer (`engine::Analyzer::sample`): RTT samples per
//! band, per hour, per minute and for the evening / off-peak split.

use super::engine::{IfAcc, minute};
use super::stages::windows::EVENING_HOURS;
use crate::model::Sample;
use chrono::{DateTime, Utc};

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
    if let Some(ch) = freq.and_then(crate::wifi::freq_to_channel) {
        ba.channels.insert(ch);
    }
}

/// Records the idle RTTs of one tick (the caller skips ticks of our own speed test).
pub(super) fn record_rtt(a: &mut IfAcc, ts: DateTime<Utc>, hour: usize, s: &Sample) {
    if let Some(r) = s.gw.as_ref().and_then(|g| g.rtt_ms) {
        a.gw_all.push(r as f32);
        a.hour_gw[hour].push(r as f32);
        a.minutes.entry(minute(ts)).or_default().gw.push(r);
    }
    if let Some(r) = s.net.rtt_ms {
        a.net_all.push(r as f32);
        a.hour_net[hour].push(r as f32);
        a.minutes.entry(minute(ts)).or_default().net.push(r);
        if EVENING_HOURS.contains(&hour) {
            a.peak_net.push(r as f32);
        } else {
            a.offpeak_net.push(r as f32);
        }
    }
}
