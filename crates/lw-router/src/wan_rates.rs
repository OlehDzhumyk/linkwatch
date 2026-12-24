//! The WAN rates between two polls of the router (tasks 0824, 0826). A rate is over the real time between the
//! answers with the two totals, with a sleep of the host. It is absent when the time or the growth is not
//! certain: a wrong rate cannot be repaired later.

use super::limits::{ANSWER_SHARE_MAX, MAX_BYTE_RATE, MAX_PKT_RATE, RATE_WINDOW_S};
use super::poll_time::PollTime;
use super::{CounterDelta, counter_delta};
use lw_model::RouterSample;

/// A total, with the time of its request and of its answer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reading {
    pub(crate) total: u64,
    pub(crate) time: PollTime,
}

/// The readings of one poll, in the order of `counter_reset::Totals`. The poll asks for them in this order.
pub(crate) type Readings = [Option<Reading>; 4];

/// The readings of the last poll with an answer, and the router that gave them.
#[derive(Debug, Clone)]
pub(crate) struct Before {
    base: String,
    readings: Readings,
}

/// Fills the rates of `sample` from the readings of this poll and of the one before. `certain`: the growth of
/// each total is known (`ResetWatch::certain`).
pub(crate) fn note(before: &mut Option<Before>, base: String, readings: Readings, certain: [bool; 4], sample: &mut RouterSample) {
    let last = before.replace(Before { base: base.clone(), readings });
    let Some(last) = last.filter(|last| last.base == base) else { return };
    let delta = |i: usize, max_rate| {
        let (last, now) = last.readings[i].zip(readings[i])?;
        let (secs, usable) = time_between(last.time, now.time);
        match counter_delta(last.total, now.total, secs, max_rate) {
            CounterDelta::Rate(_) if !(usable && certain[i]) => None,
            delta => Some(delta),
        }
    };
    let rate = |d: Option<CounterDelta>| match d {
        Some(CounterDelta::Rate(r)) => Some(r),
        Some(CounterDelta::Saturated | CounterDelta::Reset) | None => None,
    };
    let (rx, tx) = (delta(0, MAX_BYTE_RATE), delta(1, MAX_BYTE_RATE));
    sample.bytes_saturated = [&rx, &tx].contains(&&Some(CounterDelta::Saturated));
    (sample.wan_rx_mbps, sample.wan_tx_mbps) = (rate(rx).map(|r| r * 8.0 / 1e6), rate(tx).map(|r| r * 8.0 / 1e6));
    (sample.wan_rx_pps, sample.wan_tx_pps) = (rate(delta(2, MAX_PKT_RATE)), rate(delta(3, MAX_PKT_RATE)));
}

/// The real seconds from the answer `last` to the answer `now`, and if a rate can use them.
fn time_between(last: PollTime, now: PollTime) -> (f64, bool) {
    let real = now.end.real.saturating_sub(last.end.real).as_secs_f64();
    // The error of the time is as long as the answer took. In a sleep nobody knows it.
    let exact = |t: PollTime| !t.has_sleep() && t.length().as_secs_f64() <= ANSWER_SHARE_MAX * real;
    (real, RATE_WINDOW_S.contains(&real) && exact(last) && exact(now))
}

#[cfg(test)]
#[path = "wan_rates_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "wan_rates_model_tests.rs"]
mod model_tests;
