//! The WAN rates between two polls of the router (task 0824).

use super::counter_reset::Totals;
use super::poll_time::PollTime;
use super::{CounterDelta, MAX_BYTE_RATE, MAX_PKT_RATE, counter_delta};
use lw_model::RouterSample;

/// The shortest and the longest time between two polls that gives a rate, in seconds.
const RATE_WINDOW_S: std::ops::RangeInclusive<f64> = 1.0..=300.0;

/// The totals of the last poll with an answer, and the router that gave them.
#[derive(Debug, Clone)]
pub(crate) struct Before {
    base: String,
    totals: Totals,
    time: PollTime,
}

/// Fills the rates of `sample` from the totals of this poll and of the one before.
pub(crate) fn note(before: &mut Option<Before>, base: String, totals: Totals, time: PollTime, sample: &mut RouterSample) {
    let last = before.replace(Before { base, totals, time });
    let Some((last, now)) = last.zip(before.as_ref()).filter(|(last, now)| last.base == now.base) else { return };
    let dt = time.end.awake.saturating_sub(last.time.end.awake).as_secs_f64();
    if !RATE_WINDOW_S.contains(&dt) {
        return;
    }
    let delta = |i: usize, max_rate| last.totals[i].zip(now.totals[i]).map(|(p, c)| counter_delta(p, c, dt, max_rate));
    let rate = |d: Option<CounterDelta>| match d {
        Some(CounterDelta::Rate(r)) => Some(r),
        Some(CounterDelta::Saturated | CounterDelta::Reset) | None => None,
    };
    let (rx, tx) = (delta(0, MAX_BYTE_RATE), delta(1, MAX_BYTE_RATE));
    sample.bytes_saturated = [&rx, &tx].contains(&&Some(CounterDelta::Saturated));
    (sample.wan_rx_mbps, sample.wan_tx_mbps) = (rate(rx).map(|r| r * 8.0 / 1e6), rate(tx).map(|r| r * 8.0 / 1e6));
    (sample.wan_rx_pps, sample.wan_tx_pps) = (rate(delta(2, MAX_PKT_RATE)), rate(delta(3, MAX_PKT_RATE)));
}

#[cfg(test)]
#[path = "wan_rates_tests.rs"]
mod tests;
