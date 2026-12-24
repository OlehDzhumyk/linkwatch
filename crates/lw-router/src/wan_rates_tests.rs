//! Tests of the WAN rates on fake clocks: no test puts a host to sleep.

use super::*;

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

/// H1, H3: a short sleep, and failed polls with a sleep, give the rate over the real time.
#[test]
fn a_short_sleep_counts_in_the_time_of_the_rate() {
    // 90 MB in 10 s awake and 50 s asleep: 12 Mbit/s, not 72.
    let polls = [(rx(GB), at(0, 0)), (rx(GB + 90_000_000), at(10, 50)), (rx(GB + 91_500_000), at(20, 50))];
    assert_eq!(rx_mbps(&polls), [None, Some(12.0), Some(1.2)]);
    // Two polls failed: this step has no call for them.
    let polls = [(rx(GB), at(0, 0)), (rx(GB + 90_000_000), at(45, 75))];
    assert_eq!(rx_mbps(&polls), [None, Some(6.0)]);
    // The longest time of a rate is real time.
    let polls = [(rx(GB), at(0, 0)), (rx(GB + 300), at(100, 200)), (rx(GB + 600), at(200, 401))];
    assert_eq!(rx_mbps(&polls), [None, Some(8e-6), None]);
}

/// H1: nobody knows if the totals of a poll are from before or after the sleep in it.
#[test]
fn a_sleep_in_a_poll_gives_no_rate_for_it_and_for_the_next_one() {
    let after = [(rx(3 * GB), at(30, HOUR)), (rx(3 * GB + 1_500_000), at(45, HOUR))];
    let first = (rx(GB), at(0, 0));
    let in_poll = (rx(GB + 1), PollTime { start: now(14, 0), end: now(15, HOUR) });
    assert_eq!(rx_mbps(&[first, in_poll, after[0], after[1]]), [None, None, None, Some(0.8)]);
    // Windows: both clocks count the sleep, so the poll is longer than the limits of its requests.
    let both = |s: u64| Now { real: Duration::from_secs(s), awake: Duration::from_secs(s) };
    let whole = |s: u64| PollTime { start: both(s), end: both(s) };
    let polls = [
        (rx(GB), whole(0)),
        (rx(GB + 1), PollTime { start: both(15), end: both(15 + HOUR) }),
        (rx(3 * GB), whole(30 + HOUR)),
        (rx(3 * GB + 1_500_000), whole(45 + HOUR)),
    ];
    assert_eq!(rx_mbps(&polls), [None, None, None, Some(0.8)]);
    // The slowest poll of a host that is awake keeps its rate.
    let slow = (rx(GB + 3_000_000), PollTime { start: now(12, 0), end: now(30, 0) });
    assert_eq!(rx_mbps(&[first, slow]), [None, Some(0.8)]);
}

/// H4: the router restarted in the sleep. An overflow of the 32-bit total would be 172 Mbit/s.
#[test]
fn a_total_that_went_back_over_a_sleep_gives_no_rate() {
    let polls = [(rx(3 * GB), at(0, 0)), (rx(5000), at(10, 50)), (rx(5000 + 1_500_000), at(25, 50))];
    assert_eq!(rx_mbps(&polls), [None, None, Some(0.8)]);
}

/// Task 0826: the router cleared its counters while the host was awake. An overflow would be 691 Mbit/s.
#[test]
fn a_total_that_went_back_and_can_be_a_reset_gives_no_rate() {
    let polls = [(rx(3 * GB), at(0, 0)), (rx(5000), at(15, 0)), (rx(5000 + 1_500_000), at(30, 0))];
    assert_eq!(rx_mbps(&polls), [None, None, Some(0.8)]);
}

/// I3: the values of the version before task 0824, for a host that does not sleep.
#[test]
fn a_host_that_does_not_sleep_has_the_rates_as_before() {
    const TOP: u64 = u32::MAX as u64;
    let all = |b: u64, p: u64| [Some(b), Some(2 * b), Some(p), Some(3 * p)];
    // The times in ms, then: received and sent Mbit/s, received and sent packets/s, the limit mark.
    type Want = (Option<f64>, Option<f64>, Option<f64>, Option<f64>, bool);
    let none: Want = (None, None, None, None, false);
    let rows: [(&str, Totals, Totals, u64, Want); 10] = [
        (
            "growth",
            all(GB, 1000),
            all(GB + 1_000_000, 1700),
            7000,
            (Some(1.142857142857143), Some(2.285714285714286), Some(100.0), Some(300.0), false),
        ),
        ("no growth", all(GB, 9), all(GB, 9), 15_000, (Some(0.0), Some(0.0), Some(0.0), Some(0.0), false)),
        ("an overflow", rx(TOP - 99), rx(900), 10_000, (Some(0.0008), None, None, None, false)),
        ("a 32-bit total that went back", rx(3 * GB), rx(5000), 15_000, (Some(690.6518912), None, None, None, false)),
        ("a 64-bit total that went back", rx(90 * GB), rx(5000), 15_000, none),
        ("a total at its limit", rx(TOP), rx(TOP), 15_000, (None, None, None, None, true)),
        ("faster than each line", rx(0), rx(90 * GB), 15_000, none),
        ("too short", rx(GB), rx(2 * GB), 999, none),
        ("the longest", rx(GB), rx(GB + 300), 300_000, (Some(8e-6), None, None, None, false)),
        ("too long", rx(GB), rx(GB + 300), 300_001, none),
    ];
    for (case, before, after, ms, want) in rows {
        let time = |ms: u64| {
            let now = Now { real: Duration::from_millis(5000 + ms), awake: Duration::from_millis(ms) };
            PollTime { start: now, end: now }
        };
        let s = samples(&[(before, time(0)), (after, time(ms))]).remove(1);
        let got = (s.wan_rx_mbps, s.wan_tx_mbps, s.wan_rx_pps, s.wan_tx_pps, s.bytes_saturated);
        assert_eq!(got, want, "{case}");
    }
}

/// A router at its limit stays marked after a sleep.
#[test]
fn a_total_at_its_limit_is_marked_after_a_sleep_too() {
    let top = rx(u64::from(u32::MAX));
    let marks: Vec<bool> = samples(&[(top, at(0, 0)), (top, at(60, 8 * HOUR))]).into_iter().map(|s| s.bytes_saturated).collect();
    assert_eq!(marks, [false, true]);
}

#[test]
fn another_router_starts_a_new_comparison() {
    let mut before = None;
    let mut rate = |base: &str, total, s| {
        let mut sample = RouterSample::default();
        note(&mut before, base.into(), rx(total), at(s, 0), &mut sample);
        sample.wan_rx_mbps
    };
    assert_eq!([rate("a", GB, 0), rate("b", 2 * GB, 15), rate("b", 2 * GB + 1_500_000, 30)], [None, None, Some(0.8)]);
}
