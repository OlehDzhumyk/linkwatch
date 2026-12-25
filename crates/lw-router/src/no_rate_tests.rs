//! The cause of each absent rate (task 0833), one row for each row of the state table in the task file.
//! `tests/poll_rates.rs` has the causes that need a whole poll: `no_answer`, `no_total`, `failed_polls`.

use super::*;
use NoRateCause::*;

type Causes = [Option<NoRateCause>; 4];
const NONE: Causes = [None; 4];

/// Totals that no line makes from 0 in 15 s: each of them is a proof against a reset.
const BIG: [u64; 4] = [90 * GB, 80 * GB, 200_000_000, 300_000_000];
/// Totals that prove nothing.
const SMALL: [u64; 4] = [GB, 7 * GB, 1000, 2000];

fn all(cause: NoRateCause) -> Causes {
    [Some(cause); 4]
}

/// `from` after some growth: a line with 10 Gbit/s has time for it, but not from 0.
fn grown(from: [u64; 4], n: u64) -> Totals {
    from.map(|total| Some(total + n))
}

fn with(mut totals: Totals, i: usize, total: Option<u64>) -> Totals {
    totals[i] = total;
    totals
}

/// `cause` for the counter `i`, and `others` for the other three.
fn one(i: usize, cause: NoRateCause, others: Option<NoRateCause>) -> Causes {
    std::array::from_fn(|k| if k == i { Some(cause) } else { others })
}

/// The causes of each poll. Each rate has a value or a cause, never both and never none of them.
fn causes(polls: &[(Totals, PollTime)]) -> Vec<Causes> {
    let one = |s: RouterSample| {
        let NoRates { rx_mbps, tx_mbps, rx_pps, tx_pps } = s.no_rate;
        let causes = [rx_mbps, tx_mbps, rx_pps, tx_pps];
        let rates = [s.wan_rx_mbps, s.wan_tx_mbps, s.wan_rx_pps, s.wan_tx_pps];
        assert_eq!(rates.map(|rate| rate.is_none()), causes.map(|cause| cause.is_some()), "{rates:?} {causes:?}");
        causes
    };
    samples(polls).into_iter().map(one).collect()
}

/// A poll whose answers take the time from `from` to `to`, each in seconds awake and asleep.
fn span(from: (u64, u64), to: (u64, u64)) -> PollTime {
    PollTime { start: now(from.0, from.1), end: now(to.0, to.1) }
}

#[test]
fn a_time_that_gives_no_rate_has_its_cause() {
    let windows = |s: u64| Now { real: Duration::from_secs(1000 + s), awake: Duration::from_secs(1000 + s) };
    let rows = [
        ("15 s", at(0, 0), at(15, 0), NONE),
        ("the longest time", at(0, 0), at(300, 0), NONE),
        ("no time", at(0, 0), at(0, 0), all(ShortGap)),
        ("a long pause", at(0, 0), at(301, 0), all(LongGap)),
        ("a night of sleep", at(0, 0), at(15, 8 * HOUR), all(HostSlept)),
        ("a short sleep that makes the time too long", at(0, 0), at(299, 2), all(HostSlept)),
        ("a pause that is too long without the sleep in it", at(0, 0), at(301, HOUR), all(LongGap)),
        ("a short sleep counts in the time of the rate", at(0, 0), at(15, 60), NONE),
        ("a sleep in the request of this poll", at(0, 0), span((100, 0), (101, 5)), all(HostSlept)),
        ("a sleep in the request of the poll before", span((0, 0), (1, 5)), at(100, 5), all(HostSlept)),
        ("a sleep on Windows, where no clock shows it", at(0, 0), PollTime { start: windows(HOUR), end: windows(HOUR) }, all(LongGap)),
        ("a slow answer in this poll", at(0, 0), span((11, 0), (14, 0)), all(SlowAnswer)),
        ("a slow answer in the poll before", span((0, 0), (3, 0)), at(17, 0), all(SlowAnswer)),
    ];
    for (case, first, second, want) in rows {
        // On Windows `awake` counts the sleep too: the first poll has the same zero there.
        let first = if case.contains("Windows") { PollTime { start: windows(0), end: windows(0) } } else { first };
        assert_eq!(causes(&[(grown(BIG, 0), first), (grown(BIG, 9), second)]), [all(FirstPoll), want], "{case}");
    }
}

/// H2, H3: a cause of one counter does not take the place of the good rates of the others.
#[test]
fn a_total_that_gives_no_rate_has_its_cause_and_leaves_the_others() {
    const TOP: u64 = u32::MAX as u64;
    for i in 0..4 {
        let only = |cause| one(i, cause, None);
        // The totals of three polls with 15 s between them, and the causes of the second and the third one.
        let rows: [(&str, [Totals; 3], [Causes; 2]); 7] = [
            ("a 0", [grown(BIG, 0), with(grown(BIG, 1), i, Some(0)), grown(BIG, 2)], [only(ZeroTotal), only(ZeroTotal)]),
            (
                "a 0 without a proof",
                [grown(SMALL, 0), with(grown(SMALL, 1), i, Some(0)), with(grown(SMALL, 2), i, Some(0))],
                [one(i, ZeroTotal, Some(TotalWentBack)), only(ZeroTotal)],
            ),
            (
                "never above 0",
                [with(grown(BIG, 0), i, Some(0)), with(grown(BIG, 1), i, Some(0)), with(grown(BIG, 2), i, Some(0))],
                [NONE; 2],
            ),
            (
                "the limit",
                [with(grown(BIG, 0), i, Some(TOP)), with(grown(BIG, 1), i, Some(TOP)), with(grown(BIG, 2), i, Some(TOP))],
                [only(AtLimit); 2],
            ),
            (
                "too fast",
                [grown(BIG, 0), with(grown(BIG, 1), i, Some(9000 * GB)), with(grown(BIG, 2), i, Some(9000 * GB))],
                [only(TooFast), NONE],
            ),
            ("a certain reset", [grown(BIG, 0), [Some(5); 4], [Some(6); 4]], [all(TotalWentBack), NONE]),
            ("an absent total", [grown(BIG, 0), with(grown(BIG, 1), i, None), grown(BIG, 2)], [only(NoTotal), only(NoTotalBefore)]),
        ];
        for (case, totals, want) in rows {
            let polls: Vec<_> = (0..).zip(totals).map(|(n, totals)| (totals, at(15 * n, 0))).collect();
            assert_eq!(causes(&polls), [all(FirstPoll), want[0], want[1]], "{case}, counter {i}");
        }
    }
}

/// Task 0834: the small total after a 0 can hide a reset, so the others have a cause a second time.
#[test]
fn a_counter_that_comes_back_from_0_has_a_cause_for_all_four() {
    for i in 0..4 {
        let small = |n, total| with(grown(SMALL, n), i, Some(total));
        let polls: Vec<_> = [grown(SMALL, 0), small(1, 0), small(2, 0), small(3, 5), small(4, 6)].into();
        let polls: Vec<_> = (0..).zip(polls).map(|(n, totals)| (totals, at(15 * n, 0))).collect();
        let all_four = one(i, ZeroTotal, Some(TotalWentBack));
        assert_eq!(causes(&polls), [all(FirstPoll), all_four, one(i, ZeroTotal, None), all_four, NONE], "counter {i}");
    }
}

/// A total that went a little back proves nothing about the others: they went on after it, or not. The last
/// counter that went on is a proof only for the ones before it.
#[test]
fn an_overflow_that_is_not_certain_has_the_cause_of_a_total_that_went_back() {
    let top = u64::from(u32::MAX);
    let overflow = |before: Totals, after: Totals| causes(&[(before, at(0, 0)), (after, at(15, 0))])[1];
    let certain = overflow(with(grown(BIG, 0), 0, Some(top - 9)), with(grown(BIG, 1), 0, Some(5)));
    assert_eq!(certain, NONE, "a certain overflow has a rate");
    assert_eq!(overflow(with(grown(SMALL, 0), 0, Some(top - 9)), with(grown(SMALL, 1), 0, Some(5))), all(TotalWentBack));
    assert_eq!(overflow(grown(BIG, 9), with(grown(BIG, 10), 0, Some(90 * GB))), one(0, TotalWentBack, None), "a small step back");
}

/// H4: two causes at the same time. A cause of this host goes first, and a cause that another counter makes last.
#[test]
fn of_two_causes_the_first_one_in_the_order_is_stored() {
    let zero = with(grown(BIG, 1), 0, Some(0));
    let absent = with(grown(BIG, 1), 0, None);
    let limit = |rest| with(rest, 0, Some(u64::from(u32::MAX)));
    let slow = span((11, 0), (14, 0));
    let rows = [
        ("a sleep and a 0", grown(BIG, 0), zero, at(15, HOUR), all(HostSlept)),
        ("a sleep and an absent total", grown(BIG, 0), absent, at(15, HOUR), all(HostSlept)),
        ("a sleep and a reset", grown(BIG, 0), [Some(5); 4], at(15, HOUR), all(HostSlept)),
        ("a sleep and a total absent before", absent, grown(BIG, 2), at(15, HOUR), all(HostSlept)),
        ("an absent total and a long pause", grown(BIG, 0), absent, at(301, 0), one(0, NoTotal, Some(LongGap))),
        ("absent two times", absent, absent, at(15, 0), one(0, NoTotal, None)),
        ("a slow answer and a reset", grown(BIG, 0), [Some(5); 4], slow, all(SlowAnswer)),
        ("a slow answer and a 0", grown(BIG, 0), zero, slow, all(SlowAnswer)),
        (
            "the limit, and another total went back",
            limit(grown(BIG, 0)),
            limit([Some(5); 4]),
            at(15, 0),
            one(0, AtLimit, Some(TotalWentBack)),
        ),
        (
            "a 0, and another total went back",
            grown(BIG, 0),
            with([Some(5); 4], 0, Some(0)),
            at(15, 0),
            one(0, ZeroTotal, Some(TotalWentBack)),
        ),
        ("too fast, and another total went back", grown(BIG, 0), with([Some(5); 4], 0, Some(9000 * GB)), at(15, 0), all(TotalWentBack)),
    ];
    for (case, before, after, time, want) in rows {
        assert_eq!(causes(&[(before, at(0, 0)), (after, time)])[1], want, "{case}");
    }
}

/// The poller looks for the router again only after failed polls: another address is the closer cause. A sleep
/// of this host goes before both.
#[test]
fn a_router_that_was_lost_or_moved_has_its_cause() {
    let rows = [
        ("the same", "a", false, at(30, 0), None),
        ("lost", "a", true, at(30, 0), Some(FailedPolls)),
        ("moved", "b", true, at(30, 0), Some(NewAddress)),
        ("moved, not lost", "b", false, at(30, 0), Some(NewAddress)),
        ("lost in a sleep", "a", true, at(30, HOUR), Some(HostSlept)),
        ("moved in a sleep", "b", true, at(30, HOUR), Some(HostSlept)),
    ];
    for (case, base, lost, time, want) in rows {
        let readings = |time| [Reading { total: Ok(GB), time }; 4];
        let mut before = Some(Before { base: "a".into(), readings: readings(at(0, 0)), lost });
        let mut sample = RouterSample::default();
        note(&mut before, base.into(), readings(time), [None; 4], &mut sample);
        let no_rate = NoRates { rx_mbps: want, tx_mbps: want, rx_pps: want, tx_pps: want };
        assert_eq!(sample.no_rate, no_rate, "{case}");
        assert!(before.is_some_and(|before| !before.lost), "{case}: the next poll has a poll before it");
    }
}
