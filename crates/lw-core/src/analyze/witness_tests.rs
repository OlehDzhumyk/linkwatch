//! Tests of the witness data of one path (task 0628). Synthetic data only.
use super::*;

fn at(s: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
}

/// One letter for each second: `m` measured, `u` no result, `b` blind, `-` no link, ` ` no tick.
fn fed(from: i64, ticks: &str, w: &mut Witness) {
    for (i, c) in (from..).zip(ticks.chars()) {
        let (class, blind) = match c {
            'm' => (TickClass::Measured, false),
            'u' => (TickClass::NoResult, false),
            'b' => (TickClass::NoResult, true),
            '-' => (TickClass::NoLink, false),
            _ => continue,
        };
        w.feed(at(i), class, blind);
    }
}

#[test]
fn a_path_can_tell_only_with_a_result_and_without_a_blind_tick() {
    // (case, ticks from second 0, the outage of the other path [lo, hi), can tell)
    let rows = [
        ("measured", "mmmmmmmmmm", (3, 6), true),
        ("one blind tick in the outage", "mmmmbmmmmm", (3, 6), false),
        ("a blind tick at the first second", "mmmbmmmmmm", (3, 6), false),
        ("a blind tick at the last second", "mmmmmbmmmm", (3, 6), false),
        ("a blind tick just before", "mmbmmmmmmm", (3, 6), true),
        ("a blind tick just after", "mmmmmmbmmm", (3, 6), true),
        ("a long blind run around", "bbbbbbbbbb", (3, 6), false),
        ("only ticks without a result", "mmmuuummmm", (3, 6), false),
        ("one measured tick in the outage", "mmmumummmm", (3, 6), true),
        ("no result in the whole session", "uuuuuuuuuu", (3, 6), false),
        ("no result to the end of the data", "mmmuuuu", (3, 9), false),
        ("a later run without a result", "ummmmmmmuu", (3, 6), true),
        ("no link in the outage: the rule of the link decides", "uuu---uuuu", (3, 6), true),
        ("no tick in the outage and no result around it", "mu       um", (3, 6), false),
    ];
    for (case, ticks, (lo, hi), want) in rows {
        let mut w = Witness::default();
        fed(0, ticks, &mut w);
        assert_eq!(w.can_tell(at(lo), at(hi)), want, "{case}");
    }
}

/// After a clock step back the lists have no order: a blind tick must still be found.
#[test]
fn a_clock_step_back_hides_no_blind_tick() {
    let mut w = Witness::default();
    fed(100, "mmbmmmmbmm", &mut w);
    fed(50, "mmmbmmmmmm", &mut w);
    for (lo, hi, want) in [(52, 55, false), (54, 57, true), (101, 104, false), (103, 106, true), (106, 109, false)] {
        assert_eq!(w.can_tell(at(lo), at(hi)), want, "{lo} to {hi}");
    }
}
