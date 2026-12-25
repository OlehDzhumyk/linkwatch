//! Tests of the WAN rates on fake clocks: no test puts a host to sleep.

use super::super::counter_reset::{ResetWatch, Totals};
use super::super::poll_time::Now;
use super::*;
use std::time::Duration;

#[path = "zero_totals_tests.rs"]
mod zero_totals;

#[path = "no_rate_tests.rs"]
mod no_rate;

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

/// The samples of a sequence of polls of one router. The four answers of a poll take all of its time.
fn samples(polls: &[(Totals, PollTime)]) -> Vec<RouterSample> {
    let (mut before, mut resets) = (None, ResetWatch::default());
    let one = |(totals, time): &(Totals, PollTime)| {
        let mut sample = RouterSample { counter_reset: resets.note("r", *totals, *time), ..Default::default() };
        let readings = totals.map(|total| Reading { total: total.ok_or(NoRateCause::NoTotal), time: *time });
        note(&mut before, "r".into(), readings, resets.doubts(), &mut sample);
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

/// Nobody knows if a total is from before or after the sleep in its request.
#[test]
fn a_sleep_in_a_poll_gives_no_rate_for_it_and_for_the_next_one() {
    let after = [(rx(3 * GB), at(30, HOUR)), (rx(3 * GB + 1_500_000), at(45, HOUR))];
    let first = (rx(GB), at(0, 0));
    let in_poll = (rx(GB + 1), PollTime { start: now(14, 0), end: now(15, HOUR) });
    assert_eq!(rx_mbps(&[first, in_poll, after[0], after[1]]), [None, None, None, Some(0.8)]);
    // A sleep of 5 s is shorter than a fifth of the time, but the clocks show it.
    let short = (rx(GB + 1), PollTime { start: now(100, 0), end: now(101, 5) });
    assert_eq!(rx_mbps(&[first, short, (rx(GB + 2), at(200, 5))]), [None, None, None]);
    // Windows: both clocks count the sleep, so the request is long.
    let both = |s: u64| Now { real: Duration::from_secs(s), awake: Duration::from_secs(s) };
    let whole = |s: u64| PollTime { start: both(s), end: both(s) };
    let polls = [
        (rx(GB), whole(0)),
        (rx(GB + 1), PollTime { start: both(15), end: both(15 + HOUR) }),
        (rx(3 * GB), whole(30 + HOUR)),
        (rx(3 * GB + 1_500_000), whole(45 + HOUR)),
    ];
    assert_eq!(rx_mbps(&polls), [None, None, None, Some(0.8)]);
}

/// Task 0826: the time of a rate can be wrong by the length of an answer. The slowest answer (3 s) after the
/// default pause (15 s) is the limit, in the poll itself and in the one before.
#[test]
fn an_answer_that_is_long_for_its_rate_gives_no_rate() {
    let quick = |s: u64, total: u64| (rx(total), at(s, 0));
    let slow = |from: u64, to: u64, total: u64| (rx(total), PollTime { start: now(from, 0), end: now(to, 0) });
    let same = Some(0.8);
    assert_eq!(rx_mbps(&[quick(0, GB), slow(12, 15, GB + 1_500_000), quick(30, GB + 3_000_000)]), [None, same, same]);
    assert_eq!(rx_mbps(&[quick(0, GB), slow(11, 14, GB + 1_400_000)]), [None, None]);
    assert_eq!(rx_mbps(&[slow(0, 3, GB), quick(17, GB + 1_400_000)]), [None, None]);
}

/// Task 0826, H4: received and sent bytes, received and sent packets after 15 s. The second value is what each
/// of them gives: Mbit/s and packets/s.
#[test]
fn a_total_that_went_back_gives_a_rate_only_when_it_is_a_certain_overflow() {
    const TOP: u64 = u32::MAX as u64;
    // No line makes this number of packets in 15 s: a counter that goes on from here was not cleared.
    const MANY: u64 = 50_000_000;
    let all = |rx, tx, rp, tp| [Some(rx), Some(tx), Some(rp), Some(tp)];
    let none = [None; 4];
    let rows = [
        (
            "rx overflow",
            all(TOP - 99, GB, MANY, MANY),
            all(1_499_900, GB + 3_000_000, MANY + 60, MANY + 90),
            [Some(0.8), Some(1.6), Some(4.0), Some(6.0)],
        ),
        (
            "tx overflow",
            all(GB, TOP - 99, MANY, MANY),
            all(GB + 3_000_000, 1_499_900, MANY + 60, MANY + 90),
            [Some(1.6), Some(0.8), Some(4.0), Some(6.0)],
        ),
        ("rp overflow", all(GB, GB, TOP - 9, MANY), all(GB, GB, 50, MANY + 90), [Some(0.0), Some(0.0), Some(4.0), Some(6.0)]),
        (
            "two overflows",
            all(TOP - 99, TOP - 99, MANY, 7),
            all(1_499_900, 1_499_900, MANY + 60, 67),
            [Some(0.8), Some(0.8), Some(4.0), None],
        ),
        ("no proof: the others can start at 0", all(TOP - 99, GB, 7, 7), all(900, GB + 5, 9, 9), none),
        // A reset between two answers of this poll: the proof is older than the total that went back.
        ("the proof came before", all(90 * GB, 3 * GB, 7, 9), all(91 * GB, 5000, 40, 30), [Some(533.3333333333333), None, None, None]),
        ("a reset of 64-bit totals", all(90 * GB, 3 * GB, 7, 9), all(5000, 4000, 40, 30), none),
        (
            "a small step back",
            all(3 * GB, GB, MANY, MANY),
            all(3 * GB - 7, GB, MANY + 60, MANY + 90),
            [None, Some(0.0), Some(4.0), Some(6.0)],
        ),
        ("a total that leaves its limit", all(TOP, GB, MANY, MANY), all(700, GB, MANY + 60, MANY + 90), none),
    ];
    for (case, before, after, want) in rows {
        let polls = [(before, at(0, 0)), (after, at(15, 0)), (after, at(30, 0))];
        let got: Vec<_> = samples(&polls).into_iter().map(|s| [s.wan_rx_mbps, s.wan_tx_mbps, s.wan_rx_pps, s.wan_tx_pps]).collect();
        assert_eq!(got, [none, want, [Some(0.0); 4]], "{case}");
    }
}

/// The router restarted in the sleep. An overflow of the 32-bit total would be 172 Mbit/s.
#[test]
fn a_total_that_went_back_over_a_sleep_gives_no_rate() {
    let polls = [(rx(3 * GB), at(0, 0)), (rx(5000), at(10, 50)), (rx(5000 + 1_500_000), at(25, 50))];
    assert_eq!(rx_mbps(&polls), [None, None, Some(0.8)]);
    // Task 0826: the packets went on over the sleep, so it was an overflow: 1.5 MB in 30 s.
    let bytes_and_packets = |bytes: u64, packets: u64| [Some(bytes), None, Some(packets), None];
    let top = u64::from(u32::MAX);
    let polls = [(bytes_and_packets(top - 99, 90_000_000), at(0, 0)), (bytes_and_packets(1_499_900, 90_000_001), at(10, 20))];
    assert_eq!(rx_mbps(&polls), [None, Some(0.4)]);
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
    let rows: [(&str, Totals, Totals, u64, Want); 11] = [
        (
            "growth",
            all(GB, 1000),
            all(GB + 1_000_000, 1700),
            7000,
            (Some(1.142857142857143), Some(2.285714285714286), Some(100.0), Some(300.0), false),
        ),
        ("no growth", all(GB, 9), all(GB, 9), 15_000, (Some(0.0), Some(0.0), Some(0.0), Some(0.0), false)),
        (
            "an overflow",
            [Some(TOP - 99), None, Some(50_000_000), None],
            [Some(900), None, Some(50_000_010), None],
            10_000,
            (Some(0.0008), None, Some(1.0), None, false),
        ),
        // Task 0826: it was 690.6518912.
        ("a 32-bit total that went back", rx(3 * GB), rx(5000), 15_000, none),
        ("a 64-bit total that went back", rx(90 * GB), rx(5000), 15_000, none),
        ("a total at its limit", rx(TOP), rx(TOP), 15_000, (None, None, None, None, true)),
        // Task 0829: these two rows started at 0. A 0 can be a failed read, so it gives no rate at all now.
        ("faster than each line", rx(1), rx(90 * GB), 15_000, none),
        (
            "more packets than each line",
            [None, None, Some(1), Some(1)],
            [None, None, Some(30_000_002), Some(30_000_001)],
            15_000,
            (None, None, None, Some(2e6), false),
        ),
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

/// Task 0829: each of the two byte totals sets the mark, and no packet total does.
#[test]
fn a_byte_total_at_its_limit_sets_the_mark_for_both_directions() {
    let (top, free) = (Some(u64::from(u32::MAX)), Some(7));
    let rows = [
        ("received", [top, free, free, free], true),
        ("sent", [free, top, free, free], true),
        ("received packets", [free, free, top, free], false),
        ("sent packets", [free, free, free, top], false),
    ];
    for (case, totals, want) in rows {
        let last = samples(&[(totals, at(0, 0)), (totals, at(15, 0))]).remove(1);
        let rates = [last.wan_rx_mbps, last.wan_tx_mbps, last.wan_rx_pps, last.wan_tx_pps];
        assert_eq!(last.bytes_saturated, want, "{case}");
        assert_eq!(rates, totals.map(|total| (total == free).then_some(0.0)), "{case}: no rate only at the limit");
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
        let reading = |total| Reading { total, time: at(s, 0) };
        let none = reading(Err(NoRateCause::NoTotal));
        note(&mut before, base.into(), [reading(Ok(total)), none, none, none], [None; 4], &mut sample);
        sample.wan_rx_mbps
    };
    assert_eq!([rate("a", GB, 0), rate("b", 2 * GB, 15), rate("b", 2 * GB + 1_500_000, 30)], [None, None, Some(0.8)]);
}
