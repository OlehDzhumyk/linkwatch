//! Tests of the WAN rates on fake clocks: no test puts a host to sleep.

use super::super::poll_time::Now;
use super::*;
use std::time::Duration;

const GB: u64 = 1_000_000_000;
const HOUR: u64 = 3600;

/// A moment: `awake_s` awake and `asleep_s` asleep since the start.
fn now(awake_s: u64, asleep_s: u64) -> Now {
    Now { real: Duration::from_secs(1000 + awake_s + asleep_s), awake: Duration::from_secs(awake_s) }
}

/// A poll that takes no time.
fn at(awake_s: u64, asleep_s: u64) -> PollTime {
    PollTime { start: now(awake_s, asleep_s), end: now(awake_s, asleep_s) }
}

/// The samples of a sequence of polls of one router.
fn samples(polls: &[(Totals, PollTime)]) -> Vec<RouterSample> {
    let mut before = None;
    let one = |(totals, time): &(Totals, PollTime)| {
        let mut sample = RouterSample::default();
        note(&mut before, "r".into(), *totals, *time, &mut sample);
        sample
    };
    polls.iter().map(one).collect()
}

fn rx(total: u64) -> Totals {
    [Some(total), None, None, None]
}

/// The received Mbit/s of each poll.
fn rx_mbps(polls: &[(Totals, PollTime)]) -> Vec<Option<f64>> {
    samples(polls).into_iter().map(|s| s.wan_rx_mbps).collect()
}

/// Task 0824: 1 GB in 60 s awake and 8 h asleep is not 133 Mbit/s.
#[test]
fn a_sleep_between_two_polls_gives_no_rate_and_the_next_poll_gives_one() {
    let polls = [(rx(5 * GB), at(0, 0)), (rx(6 * GB), at(60, 8 * HOUR)), (rx(6 * GB + 1_500_000), at(75, 8 * HOUR))];
    assert_eq!(rx_mbps(&polls), [None, None, Some(0.8)]);
}
