//! The counts per value against the exact percentile of the same list (`engine::pct`), and the
//! bound of their size.

use super::super::engine::pct;
use super::*;

/// A fixed pseudo-random row of numbers from 0 to 1 (a 64-bit linear congruential generator).
fn random(seed: u64) -> impl Iterator<Item = f64> {
    std::iter::successors(Some(seed), |x| Some(x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407)))
        .skip(1)
        .map(|x| (x >> 11) as f64 / (1u64 << 53) as f64)
}

/// `n` RTTs from `lo` to `hi` ms, each doubling with the same share.
fn spread(seed: u64, n: usize, lo: f64, hi: f64) -> Vec<f64> {
    random(seed).take(n).map(|r| lo * (hi / lo).powf(r)).collect()
}

fn exact(v: &[f64], p: f64) -> Option<f64> {
    pct(&mut v.iter().map(|x| *x as f32).collect::<Vec<_>>(), p)
}

const PARTS: [f64; 5] = [0.0, 0.5, 0.95, 0.99, 1.0];

/// The same number, also for NaN and the sign of zero.
fn same(a: Option<f64>, b: Option<f64>) -> bool {
    a.map(f64::to_bits) == b.map(f64::to_bits)
}

#[test]
fn a_list_with_few_different_values_gives_the_exact_percentile() {
    let rows: [(&str, Vec<f64>); 12] = [
        ("no value", vec![]),
        ("one value", vec![3.2]),
        ("two far values: the upper one is the median", vec![1.0, 900.0]),
        ("even count between two far values", vec![1.0, 1.1, 800.0, 900.0]),
        ("equal values, more than one buffer", vec![15.0; 10_000]),
        ("one 60 s outlier", [vec![2.0; 99], vec![60_000.0]].concat()),
        ("below 0.1 ms", vec![0.03, 0.01, 0.09, 0.0, 0.02]),
        ("infinite and negative values", vec![f64::INFINITY, -1.0, 2.0, f64::NEG_INFINITY, -0.0, 0.0, -7.5]),
        ("NaN sorts last", vec![f64::NAN, 1.0, 2.0]),
        ("a tick day on a grid of 0.1 ms", (0..86_400).map(|i| f64::from(i * 7919 % 4000) / 10.0).collect()),
        ("one hour, all values different", spread(1, 3600, 0.2, 900.0)),
        ("as many different values as the list keeps", spread(2, MAX_VALUES, 2.0, 30.0)),
    ];
    for (name, v) in rows {
        for p in PARTS {
            let (got, want) = (quantile([&mut RttCounts::of(v.iter().copied())], p), exact(&v, p));
            assert!(same(got, want), "{name}, part {p}: {got:?}, exact {want:?}");
        }
    }
}

#[test]
fn a_long_list_stays_within_the_stated_error() {
    let rows = [
        ("usual home line", spread(3, 200_000, 8.0, 40.0)),
        ("a quiet cable", spread(4, 200_000, 0.02, 0.2)),
        ("every RTT that a list is made for", spread(5, 200_000, 0.001, 65_000.0)),
        ("two far groups, the median between them", [spread(6, 50_000, 1.0, 2.0), spread(7, 50_000, 500.0, 900.0)].concat()),
        ("a usual line and one 60 s outlier", [spread(8, 100_000, 8.0, 40.0), vec![60_000.0]].concat()),
        // An idle router reports a rate of 0; the smallest value above 0 is not 0.
        ("more than half zeros", [vec![0.0; 5500], spread(16, 4500, 0.1, 100.0)].concat()),
        ("negative values", spread(9, 50_000, 1.0, 100.0).into_iter().map(|v| -v).collect()),
    ];
    for (name, v) in rows {
        let mut l = RttCounts::of(v.iter().copied());
        for p in PARTS {
            let (got, want) = (quantile([&mut l], p).unwrap(), exact(&v, p).unwrap());
            let error = if got == want { 0.0 } else { (got - want).abs() / want.abs() };
            assert!(error <= MAX_RELATIVE_ERROR, "{name}, part {p}: {got}, exact {want}, error {error}");
        }
        assert!(l.dropped_bits > 0, "{name}: the row must test joined values");
        assert!(l.counts.len() <= MAX_VALUES, "{name}: {} values", l.counts.len());
    }
}

/// An infinity in a list that dropped bits stays an infinity: it has no middle of a step.
#[test]
fn infinities_stay_at_the_ends_of_a_long_list() {
    let v = [spread(10, 50_000, 1.0, 1000.0), vec![f64::INFINITY, f64::NEG_INFINITY]].concat();
    let mut l = RttCounts::of(v);
    assert!(l.dropped_bits > 0);
    assert_eq!((quantile([&mut l], 0.0), quantile([&mut l], 1.0)), (Some(f64::NEG_INFINITY), Some(f64::INFINITY)));
}

/// The live report reads the lists after each refresh; a full analysis reads them once.
#[test]
fn the_order_of_the_values_and_reads_between_them_change_nothing() {
    let mut v = spread(11, 60_000, 0.5, 300.0);
    let mut once = RttCounts::of(v.iter().copied());
    v.reverse();
    let mut live = RttCounts::default();
    for (i, x) in v.iter().enumerate() {
        live.push(*x);
        if i % 777 == 0 {
            quantile([&mut live], 0.5);
        }
    }
    once.settle();
    live.settle();
    assert!(once.dropped_bits > 0);
    assert_eq!((once.dropped_bits, &once.counts, once.len()), (live.dropped_bits, &live.counts, live.len()));
}

/// The day, the evening and the rest of the day are read from the lists of their hours.
#[test]
fn lists_read_together_give_the_percentile_of_all_their_values() {
    // Hours with a few slow values beside hours with many fast ones, and hours without data: a
    // median of the medians would be far from the median of all values.
    let short = [spread(12, 3000, 1.0, 3.0), vec![], vec![700.0], spread(13, 40, 400.0, 500.0), vec![]];
    let long = [spread(14, 90_000, 1.0, 3.0), vec![], spread(15, 9000, 400.0, 500.0), vec![700.0]];
    for (name, hours, error) in [("exact lists", &short[..], 0.0), ("joined values", &long[..], MAX_RELATIVE_ERROR)] {
        let mut lists: Vec<RttCounts> = hours.iter().map(|h| RttCounts::of(h.iter().copied())).collect();
        for p in PARTS {
            let (got, want) = (quantile(&mut lists, p).unwrap(), exact(&hours.concat(), p).unwrap());
            assert!((got - want).abs() <= error * want, "{name}, part {p}: {got}, exact {want}");
        }
    }
    assert_eq!(quantile([&mut RttCounts::default(), &mut RttCounts::default()], 0.5), None);
    assert_eq!(quantile([], 0.5), None);
}
