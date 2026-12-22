//! Tests of the not-measured times of one path (task 0622). Synthetic data only.
use super::*;

const TICK: Duration = Duration::seconds(1);

fn at(ms: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::milliseconds(ms)
}

/// A tick: its time in ms, and whether it is measured.
type Tick = (i64, bool);

/// Case, ticks, the not-measured times in ms.
type Row = (&'static str, Vec<Tick>, &'static [(i64, i64)]);

/// Measured ticks at each second from `from` to before `to`.
fn up(from: i64, to: i64) -> Vec<Tick> {
    (from..to).map(|s| (s * 1000, true)).collect()
}

/// Ticks without a measurement at each second from `from` to before `to`.
fn out(from: i64, to: i64) -> Vec<Tick> {
    (from..to).map(|s| (s * 1000, false)).collect()
}

fn fed(ticks: &[Tick]) -> NotMeasured {
    let mut n = NotMeasured::default();
    for &(ms, measured) in ticks {
        if measured { n.measured(at(ms), TICK) } else { n.not_measured(at(ms)) }
    }
    n
}

/// The path is measured from `from_ms` to `to_ms`: the first tick, and the end of the last one. The
/// ticks between them change nothing.
fn up_for(n: &mut NotMeasured, from_ms: i64, to_ms: i64) {
    n.measured(at(from_ms), TICK);
    n.end = Some(at(to_ms));
}

/// Each row: the ticks of a session from 0 to 100 s, and its not-measured times in ms.
#[test]
fn the_time_outside_the_measured_ticks_is_not_measured() {
    let rows: [Row; 15] = [
        ("all measured", up(0, 100), &[]),
        ("no sample for 10 s", [up(0, 40), up(50, 100)].concat(), &[(40_000, 50_000)]),
        ("ticks without a measurement", [up(0, 40), out(40, 50), up(50, 100)].concat(), &[(40_000, 50_000)]),
        ("one tick without a measurement", [up(0, 40), out(40, 41), up(41, 100)].concat(), &[(40_000, 41_000)]),
        ("one skipped tick", [up(0, 40), up(41, 100)].concat(), &[(40_000, 41_000)]),
        ("a tick 0.4 s late is jitter", [up(0, 40), vec![(40_400, true)], up(41, 100)].concat(), &[]),
        ("a tick 0.6 s late", [up(0, 40), vec![(40_600, true)], up(41, 100)].concat(), &[(40_000, 40_600)]),
        ("measured only in the middle", up(20, 30), &[(0, 20_000), (30_000, 100_000)]),
        ("never measured", out(0, 100), &[(0, 100_000)]),
        // The clock goes from 60 s back to 30 s. The same times came twice, and each must be measured.
        ("a step back, all measured", [up(0, 60), up(30, 100)].concat(), &[]),
        ("a step back, then a hole", [up(0, 60), up(30, 40), up(50, 100)].concat(), &[(40_000, 50_000)]),
        ("a step back into ticks without a link", [up(0, 60), out(30, 50), up(50, 100)].concat(), &[(30_000, 50_000)]),
        // The clock was ahead at the start, and the step goes to before the first tick (review r1 f1).
        ("a step back to before the first tick", [up(60, 65), up(0, 100)].concat(), &[]),
        ("the same, then a hole", [up(60, 65), up(0, 40), up(50, 100)].concat(), &[(40_000, 50_000)]),
        ("the same, then no link", [up(60, 65), out(10, 20), up(20, 100)].concat(), &[(0, 20_000)]),
    ];
    for (case, ticks, want) in rows {
        let want: Vec<Span> = want.iter().map(|&(from, to)| (at(from), at(to))).collect();
        assert_eq!(fed(&ticks).spans((at(0), at(100_000)), TICK), want, "{case}");
    }
}

/// A step back can bring a time before the others, over two of them, or inside one.
#[test]
fn a_time_from_after_a_step_back_keeps_the_list_sorted_and_apart() {
    let first = [up(0, 20), up(30, 50), up(60, 100)].concat();
    let rows: [Row; 3] = [
        ("before the others", [up(5, 10), up(15, 100)].concat(), &[(10_000, 15_000), (20_000, 30_000), (50_000, 60_000)]),
        ("over both", [up(5, 25), up(55, 100)].concat(), &[(20_000, 60_000)]),
        ("inside one", [up(5, 22), up(25, 100)].concat(), &[(20_000, 30_000), (50_000, 60_000)]),
    ];
    for (case, second, want) in rows {
        let want: Vec<Span> = want.iter().map(|&(from, to)| (at(from), at(to))).collect();
        assert_eq!(fed(&[first.clone(), second].concat()).spans((at(0), at(100_000)), TICK), want, "{case}");
    }
}

/// 30 days with a path that loses its link for 3 s in each minute: 43 200 spans. The list keeps its
/// bound, and each time without a link stays in it.
#[test]
fn thirty_days_of_short_outs_keep_the_bound_and_lose_only_proof() {
    const MINUTES: i64 = 30 * 24 * 60;
    let mut n = NotMeasured::default();
    for m in 0..MINUTES {
        up_for(&mut n, m * 60_000 + 3_000, (m + 1) * 60_000);
        assert!(n.spans.len() <= NOT_MEASURED_MAX_SPANS && n.spans.capacity() <= NOT_MEASURED_MAX_SPANS, "minute {m}");
    }
    assert!(n.spans.windows(2).all(|w| w[0].1 < w[1].0), "sorted and apart");
    let covered = |from, to| n.spans[n.spans.partition_point(|s| s.1 < at(to))..].first().is_some_and(|s| s.0 <= at(from));
    for m in 1..MINUTES {
        assert!(covered(m * 60_000, m * 60_000 + 3_000), "minute {m}: the time without a link is not measured");
    }
}

/// A path with a hole of 2 s in each hour, and one day with a hole of 2 s in each 3 s (28 800 spans):
/// only times of the bad day are joined.
#[test]
fn a_bad_day_does_not_take_the_proof_of_the_good_ones() {
    let mut n = NotMeasured::default();
    let mut day = |from_s: i64, step: i64| {
        for s in (0..86_400).step_by(step as usize) {
            up_for(&mut n, (from_s + s) * 1000, (from_s + s + step - 2) * 1000);
        }
    };
    day(0, 3600);
    day(86_400, 3);
    day(2 * 86_400, 3600);
    let spans = n.spans((at(0), at(3 * 86_400_000)), TICK);
    let good = |from: i64, to: i64| spans.iter().filter(|s| s.0 >= at(from * 1000) && s.1 <= at(to * 1000)).count();
    assert_eq!((good(3000, 86_000), good(2 * 86_400 + 3000, 3 * 86_400)), (23, 24), "the holes of 2 s of the good days");
}
