//! A total of 0 (task 0829): some routers answer 0 when they cannot read the interface, and a router that
//! restarted answers 0 too. The state table is in the task file.

use super::*;

/// The four rates of a poll, and its reset mark.
type Got = ([Option<f64>; 4], Option<bool>);

/// Another growth for each counter in 15 s, and its rate: Mbit/s and packets/s.
const GROWTH: [u64; 4] = [1_500_000, 3_000_000, 60, 90];
const FULL: [Option<f64>; 4] = [Some(0.8), Some(1.6), Some(4.0), Some(6.0)];
const NONE: [Option<f64>; 4] = [None; 4];
const ZERO: Totals = [Some(0); 4];

/// Totals before the 0. No line makes the packets in a minute: each of them is a proof against a reset.
const OLD: [u64; 4] = [3 * GB, 2 * GB, 200_000_000, 300_000_000];
/// Totals of a router that started again a short time ago.
const SMALL: [u64; 4] = [5000, 4000, 40, 30];

/// The totals `from` after `n` times 15 s.
fn later(from: [u64; 4], n: u64) -> Totals {
    std::array::from_fn(|i| Some(from[i] + n * GROWTH[i]))
}

/// `totals` with another answer of the counter `i`.
fn with(mut totals: Totals, i: usize, answer: Option<u64>) -> Totals {
    totals[i] = answer;
    totals
}

fn without(i: usize) -> [Option<f64>; 4] {
    let mut rates = FULL;
    rates[i] = None;
    rates
}

fn got(polls: &[(Totals, PollTime)]) -> Vec<Got> {
    let rates = |s: &RouterSample| [s.wan_rx_mbps, s.wan_tx_mbps, s.wan_rx_pps, s.wan_tx_pps];
    samples(polls).iter().map(|s| (rates(s), s.counter_reset)).collect()
}

/// Polls with 15 s between them.
fn each_15_s(polls: &[Totals]) -> Vec<Got> {
    let polls: Vec<_> = (0..).zip(polls).map(|(i, totals)| (*totals, at(15 * i, 0))).collect();
    got(&polls)
}

/// The example of the task: it gave 1600 Mbit/s.
#[test]
fn the_total_after_a_0_is_not_the_growth_of_one_poll() {
    let polls = [(rx(3 * GB), at(0, 0)), (rx(0), at(15, 0)), (rx(3 * GB + 1_000_000), at(30, 0)), (rx(3 * GB + 2_500_000), at(45, 0))];
    assert_eq!(rx_mbps(&polls), [None, None, None, Some(0.8)]);
}

/// H1, H2, H3: the old totals come back. The packets prove that no reset was between.
#[test]
fn a_failed_read_of_all_totals_gives_no_rate_and_no_reset_mark() {
    let one = [later(OLD, 0), ZERO, later(OLD, 2), later(OLD, 3)];
    assert_eq!(each_15_s(&one), [(NONE, None), (NONE, None), (NONE, Some(false)), (FULL, Some(false))]);
    let two = [later(OLD, 0), ZERO, ZERO, later(OLD, 3), later(OLD, 4)];
    assert_eq!(each_15_s(&two), [(NONE, None), (NONE, None), (NONE, None), (NONE, Some(false)), (FULL, Some(false))]);
    let first = [ZERO, later(OLD, 1), later(OLD, 2)];
    assert_eq!(each_15_s(&first), [(NONE, None), (NONE, Some(false)), (FULL, Some(false))]);
    let first_two = [ZERO, ZERO, later(OLD, 2), later(OLD, 3)];
    assert_eq!(each_15_s(&first_two)[2..], [(NONE, Some(false)), (FULL, Some(false))]);
}

/// H2: another total went on, so the router was not cleared.
#[test]
fn a_0_in_one_counter_takes_only_its_own_rate() {
    for i in 0..4 {
        let polls = [later(OLD, 0), with(later(OLD, 1), i, Some(0)), later(OLD, 2), later(OLD, 3)];
        let went_on = |rates| (rates, Some(false));
        assert_eq!(each_15_s(&polls), [(NONE, None), went_on(without(i)), went_on(without(i)), went_on(FULL)], "counter {i}");
        let first = [with(later(OLD, 0), i, Some(0)), later(OLD, 1), later(OLD, 2)];
        assert_eq!(each_15_s(&first), [(NONE, None), went_on(without(i)), went_on(FULL)], "counter {i} at the start");
    }
}

/// H2: the 0 can be a reset, and then the growth of the other totals is not known. The second 0 says nothing
/// new, so it takes no rate of another counter.
#[test]
fn a_0_without_a_proof_takes_all_rates_one_time() {
    let small = |i, n| with(later([GB, 7 * GB, 1000, 2000], n), i, Some(0));
    for i in 0..4 {
        let polls = [later([GB, 7 * GB, 1000, 2000], 0), small(i, 1), small(i, 2), small(i, 3)];
        assert_eq!(each_15_s(&polls), [(NONE, None), (NONE, None), (without(i), None), (without(i), None)], "counter {i}");
    }
}

/// Task 0834: a small total after a 0 is a real start at the 0, or a failed read and then a reset. Nobody can
/// tell them apart, so it takes the rates of all four a second time.
#[test]
fn a_counter_that_comes_back_from_0_with_a_small_total_takes_all_rates_again() {
    // The bytes received can have had an overflow, so they give no mark. The others can not.
    let marks = [None, Some(true), Some(true), Some(true)];
    for (i, mark) in marks.into_iter().enumerate() {
        let small = |n, total| with(later([GB, 7 * GB, 1000, 2000], n), i, Some(total));
        let polls = [small(0, [GB, 7 * GB, 1000, 2000][i]), small(1, 0), small(2, 0), small(3, 5), small(4, 5 + GROWTH[i])];
        let want = [(NONE, None), (NONE, None), (without(i), None), (NONE, mark), (FULL, None)];
        assert_eq!(each_15_s(&polls), want, "counter {i}");
    }
}

/// Review 0833, f1, f2: the 0 is a failed read, and the router really cleared its counters before the next poll.
/// All other totals are above their old values, so only the counter that was 0 shows the reset.
#[test]
fn a_reset_after_a_failed_read_gives_no_rate_over_it() {
    let hidden = [
        [Some(900_000), Some(4000), Some(40), Some(30)],
        [Some(0), Some(4100), Some(41), Some(31)],
        [Some(9000), Some(8000), Some(90), Some(80)],
    ];
    assert_eq!(each_15_s(&hidden)[2], (NONE, None));
    // The sent bytes proved at the 0 that no reset came before it.
    let proved = [
        [Some(90 * GB), Some(90 * GB), Some(1000), Some(2000)],
        [Some(0), Some(120 * GB), Some(1010), Some(2010)],
        [Some(5000), None, Some(5000), Some(6000)],
    ];
    let got = each_15_s(&proved);
    assert_eq!([got[1].1, got[2].1], [Some(false), Some(true)]);
    assert_eq!(got[2].0, NONE);
}

/// H3: a router that really starts at 0 has rates again from its second total above 0.
#[test]
fn a_real_start_at_0_has_a_rate_again_and_one_reset_mark() {
    for zeros in 1..4 {
        let mut polls = vec![later(OLD, 0)];
        polls.extend(vec![ZERO; zeros]);
        polls.extend([later(SMALL, 0), later(SMALL, 1), later(SMALL, 2)]);
        let mut want = vec![(NONE, None); 1 + zeros];
        want.extend([(NONE, Some(true)), (FULL, None), (FULL, None)]);
        assert_eq!(each_15_s(&polls), want, "{zeros} times 0");
    }
}

/// H4, E1: the mark has the time since the total before the 0.
#[test]
fn a_sleep_or_an_absent_total_after_a_0_gives_no_rate_and_no_false_mark() {
    let polls = |after: Totals, asleep| got(&[(later(OLD, 0), at(0, 0)), (ZERO, at(15, 0)), (after, at(30, asleep))])[2];
    assert_eq!(polls(later(OLD, 2), 8 * HOUR), (NONE, None), "a night: the totals can come from 0");
    assert_eq!(polls(later(SMALL, 0), 8 * HOUR), (NONE, None), "a night: the packets can have an overflow");
    assert_eq!(polls(later(SMALL, 0), 60), (NONE, Some(true)), "a short sleep leaves no time for it");
    // The sleep before the 0 counts too: the total before it is from the evening.
    let evening = [(later(OLD, 0), at(0, 0)), (ZERO, at(15, 8 * HOUR)), (later(SMALL, 0), at(30, 8 * HOUR))];
    assert_eq!(got(&evening)[2], (NONE, None));
    let absent = [later(OLD, 0), ZERO, [None; 4], later(SMALL, 0), later(SMALL, 1)];
    assert_eq!(each_15_s(&absent)[2..], [(NONE, None), (NONE, None), (FULL, None)]);
}

/// E2: one counter is 0 while the others already show the reset.
#[test]
fn one_reset_is_marked_one_time_when_a_counter_is_still_0() {
    for i in 0..4 {
        let polls = [later([90 * GB; 4], 0), with(later(SMALL, 0), i, Some(0)), later(SMALL, 1), later(SMALL, 2)];
        assert_eq!(each_15_s(&polls), [(NONE, None), (NONE, Some(true)), (without(i), None), (FULL, None)], "counter {i}");
    }
}

/// E3, I3: no traffic, or a router that has no such counter.
#[test]
fn a_counter_that_was_never_above_0_has_the_rate_0_as_before() {
    assert_eq!(each_15_s(&[ZERO; 3]), [(NONE, None), ([Some(0.0); 4], None), ([Some(0.0); 4], None)]);
}
