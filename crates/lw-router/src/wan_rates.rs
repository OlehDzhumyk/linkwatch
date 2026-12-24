//! The WAN rates between two polls of the router (task 0824). A rate is over the real time, with a sleep of
//! the host. It is absent when that time is not certain: a wrong rate cannot be repaired later.

use super::counter_reset::Totals;
use super::poll_time::{Now, PollTime};
use super::{CounterDelta, MAX_BYTE_RATE, MAX_PKT_RATE, counter_delta};
use lw_model::RouterSample;
use std::time::Duration;

/// The shortest and the longest time between two polls that gives a rate, in seconds.
const RATE_WINDOW_S: std::ops::RangeInclusive<f64> = 1.0..=300.0;

/// The totals of the last poll with an answer, and the router that gave them. There is none after a poll with a
/// sleep in it: the time of its totals is not known, so the next poll has no rate, and the one after it has.
#[derive(Debug, Clone)]
pub(crate) struct Before {
    base: String,
    totals: Totals,
    at: Now,
}

/// Fills the rates of `sample` from the totals of this poll and of the one before.
pub(crate) fn note(before: &mut Option<Before>, base: String, totals: Totals, time: PollTime, sample: &mut RouterSample) {
    let last = before.take();
    if time.has_sleep() {
        return;
    }
    let now = before.insert(Before { base, totals, at: time.end });
    let Some(last) = last.filter(|last| last.base == now.base) else { return };
    let secs = |clock: fn(&Now) -> Duration| clock(&now.at).saturating_sub(clock(&last.at)).as_secs_f64();
    let (real, awake) = (secs(|n| n.real), secs(|n| n.awake));
    if !RATE_WINDOW_S.contains(&awake) {
        return;
    }
    let slept = now.at.slept_since(last.at);
    // A total that went back is an overflow or a reset. In a sleep the host saw nothing of a restart.
    let certain = |i: usize| !(slept && totals[i] < last.totals[i]);
    let delta = |i: usize, max_rate| last.totals[i].zip(totals[i]).filter(|_| certain(i)).map(|(p, c)| counter_delta(p, c, real, max_rate));
    let rate = |d: Option<CounterDelta>| match d {
        // The mean of a long sleep says nothing about the line now.
        Some(CounterDelta::Rate(r)) => RATE_WINDOW_S.contains(&real).then_some(r),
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
