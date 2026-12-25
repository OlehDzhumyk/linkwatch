//! The WAN rates between two polls of the router (tasks 0824, 0826). A rate is over the real time between the
//! answers with the two totals, with a sleep of the host. It is absent when the time or the growth is not
//! certain: a wrong rate cannot be repaired later.

use super::counter_reset::MAX_RATES;
use super::limits::{ANSWER_SHARE_MAX, RATE_WINDOW_S};
use super::poll_time::PollTime;
use super::{CounterDelta, counter_delta};
use lw_model::{NoRateCause, NoRates, RouterSample};

/// The answer to the request for one total, with the time of the request and of the answer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reading {
    /// The total, or why there is none.
    pub(crate) total: Result<u64, NoRateCause>,
    pub(crate) time: PollTime,
}

/// The readings of one poll, in the order of `counter_reset::Totals`. The poll asks for them in this order.
pub(crate) type Readings = [Reading; 4];

/// The readings of the last poll with an answer, and the router that gave them.
#[derive(Debug, Clone)]
pub(crate) struct Before {
    base: String,
    readings: Readings,
    /// So many polls failed since then that linkwatch looks for the router again.
    pub(crate) lost: bool,
}

/// Fills the rates of `sample` from the readings of this poll and of the one before, or the cause of each absent
/// one. `doubts`: why the growth of a total is not certain (`ResetWatch::doubts`).
pub(crate) fn note(
    before: &mut Option<Before>,
    base: String,
    readings: Readings,
    doubts: [Option<NoRateCause>; 4],
    sample: &mut RouterSample,
) {
    let last = before.replace(Before { base: base.clone(), readings, lost: false });
    let rates: [Result<f64, NoRateCause>; 4] = std::array::from_fn(|i| {
        let last = last.as_ref().ok_or(NoRateCause::FirstPoll)?;
        rate(last, &base, i, readings[i], doubts[i])
    });
    let same = last.filter(|last| last.base == base && !last.lost);
    // The mark needs no certain time: only a rate does.
    sample.bytes_saturated =
        same.is_some_and(|last| (0..2).any(|i| delta(last.readings[i], readings[i], MAX_RATES[i]) == Ok(CounterDelta::Saturated)));
    let mbps = |bytes: f64| bytes * 8.0 / 1e6;
    let [rx, tx, rx_pkts, tx_pkts] = rates;
    (sample.wan_rx_mbps, sample.wan_tx_mbps) = (rx.ok().map(mbps), tx.ok().map(mbps));
    (sample.wan_rx_pps, sample.wan_tx_pps) = (rx_pkts.ok(), tx_pkts.ok());
    sample.no_rate = NoRates { rx_mbps: rx.err(), tx_mbps: tx.err(), rx_pps: rx_pkts.err(), tx_pps: tx_pkts.err() };
}

/// The growth of counter `i` in one second, or the first cause against it in the order of [`NoRateCause`].
fn rate(last: &Before, base: &str, i: usize, now: Reading, doubt: Option<NoRateCause>) -> Result<f64, NoRateCause> {
    let before = last.readings[i];
    if host_slept(before.time, now.time) {
        return Err(NoRateCause::HostSlept);
    }
    if last.base != base {
        return Err(NoRateCause::NewAddress);
    }
    if last.lost {
        return Err(NoRateCause::FailedPolls);
    }
    let delta = delta(before, now, MAX_RATES[i])?;
    check_time(before.time, now.time)?;
    match (delta, doubt) {
        // A total that went back always has a doubt, so a delta without one is too fast.
        (CounterDelta::Saturated, _) => Err(NoRateCause::AtLimit),
        (CounterDelta::Rate(_) | CounterDelta::Reset, Some(doubt)) => Err(doubt),
        (CounterDelta::Rate(rate), None) => Ok(rate),
        (CounterDelta::Reset, None) => Err(NoRateCause::TooFast),
    }
}

/// The step between two totals, or which of them is absent.
fn delta(before: Reading, now: Reading, max_rate: f64) -> Result<CounterDelta, NoRateCause> {
    let total = now.total?;
    let before_total = before.total.map_err(|_| NoRateCause::NoTotalBefore)?;
    Ok(counter_delta(before_total, total, seconds(before.time, now.time), max_rate))
}

/// The real seconds from the answer `last` to the answer `now`.
fn seconds(last: PollTime, now: PollTime) -> f64 {
    now.end.real.saturating_sub(last.end.real).as_secs_f64()
}

/// A sleep of the host takes the rate: one in a request, because nobody knows if the total is from before it, or
/// one between the answers that makes their time too long.
fn host_slept(last: PollTime, now: PollTime) -> bool {
    let awake = now.end.awake.saturating_sub(last.end.awake).as_secs_f64();
    let longest = *RATE_WINDOW_S.end();
    let too_long_by_sleep = now.end.slept_since(last.end) && seconds(last, now) > longest && awake <= longest;
    last.has_sleep() || now.has_sleep() || too_long_by_sleep
}

/// Why a rate cannot use the time between two answers. The host did not sleep in a request.
fn check_time(last: PollTime, now: PollTime) -> Result<(), NoRateCause> {
    let real = seconds(last, now);
    if real < *RATE_WINDOW_S.start() {
        return Err(NoRateCause::ShortGap);
    }
    if real > *RATE_WINDOW_S.end() {
        return Err(NoRateCause::LongGap);
    }
    // The error of the time is as long as the answer took.
    let slow = |t: PollTime| t.length().as_secs_f64() > ANSWER_SHARE_MAX * real;
    if slow(last) || slow(now) { Err(NoRateCause::SlowAnswer) } else { Ok(()) }
}

#[cfg(test)]
#[path = "wan_rates_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "wan_rates_model_tests.rs"]
mod model_tests;
