//! Task 0827: `prev_duration_s` is the true time, also when the wall clock steps.

use super::*;
use std::time::Duration;

const HOUR_S: i64 = 3600;
/// The host started this long before the run.
const BOOT_S: i64 = 500;

/// `true_s` seconds into the run, with the wall clock `wall_off_s` away from the right time.
fn live(true_s: i64, wall_off_s: i64) -> Moment {
    Moment::live(t0() + chrono::Duration::seconds(true_s + wall_off_s), u64::try_from(BOOT_S + true_s).unwrap() * 1_000_000_000)
}

/// The durations of the changes `ok` (at tick 0) and `lan_down` (from the bad ticks 8 to 10, so 10 s
/// later by the debounce of 3). `time` gives the moment of each second.
fn held(time: impl Fn(i64) -> Moment) -> f64 {
    let mut c = PathClassifier::new(cfg(), time(0));
    let changes: Vec<Transition> =
        (0..=10).filter_map(|i| c.feed(&sample(i < 8, i < 8, if i < 8 { 3 } else { 0 }), true, time(i)).1).collect();
    assert_eq!(changes.iter().map(|t| t.to).collect::<Vec<_>>(), [PathState::Ok, PathState::LanDown]);
    assert_eq!((changes[1].at, c.since()), (time(10).at, time(10).at), "the wall time still names the moment");
    changes[1].prev_duration_s
}

#[test]
fn a_clock_step_does_not_change_the_duration_of_a_state() {
    // (row, first second with the new wall clock, the step in seconds)
    let rows = [
        ("no step", 0, 0),
        ("1 h back", 1, -HOUR_S),
        ("1 h forward", 1, HOUR_S),
        ("H1: 1 h back in the tick of the change", 10, -HOUR_S),
        ("H1: 1 h forward in the tick of the change", 10, HOUR_S),
    ];
    for (row, from, step) in rows {
        assert_eq!(held(|i| live(i, if i >= from { step } else { 0 })), 10.0, "{row}");
    }
}

/// The boot clock counts the sleep, so the state lasted 2 h longer. A step in the sleep adds nothing.
#[test]
fn a_sleep_stays_in_the_duration() {
    let slept = |i: i64| if i >= 5 { 2 * HOUR_S } else { 0 };
    for step in [0, -HOUR_S, HOUR_S] {
        assert_eq!(held(|i| live(i + slept(i), if i >= 5 { step } else { 0 })), (2 * HOUR_S + 10) as f64, "step {step}");
    }
}

/// H4: a replay knows the wall time only, also when one side has a boot time.
#[test]
fn a_replay_counts_by_the_wall_time() {
    let wall = |i: i64| Moment::from(t0() + chrono::Duration::seconds(i));
    assert_eq!(held(wall), 10.0);
    assert_eq!(held(|i| if i == 0 { wall(0) } else { live(i, 0) }), 10.0, "the start has no boot time");
    assert_eq!(held(|i| if i == 10 { wall(10) } else { live(i, 0) }), 10.0, "the end has no boot time");
}

/// The value has whole milliseconds on both clocks, and 0 ns is a failed read, not the start of the host.
#[test]
fn a_moment_has_milliseconds_and_knows_a_failed_read() {
    let ns = |boot: u64| Moment::live(t0(), boot);
    assert_eq!(ns(3_001_999_999).since(ns(1_000_000_000)), 2.001);
    let ms = |n| Moment::from(t0() + chrono::Duration::microseconds(n));
    assert_eq!(ms(2_001_999).since(ms(0)), 2.001);
    assert_eq!(ns(0).boot, None);
    assert_eq!(ns(1).boot, Some(Duration::from_nanos(1)));
}
