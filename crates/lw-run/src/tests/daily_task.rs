//! The plan of the daily summaries on a fake clock (ADR 0013 D6 rule 2).

use super::*;
use chrono::TimeZone;

fn at(day: u32, h: u32, m: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, day, h, m, 0).unwrap()
}

fn job(day: u32) -> DayJob {
    (PathBuf::from("/data/s1"), NaiveDate::from_ymd_opt(2026, 3, day).unwrap())
}

/// Runs the plan minute by minute from `from` for `minutes`; a built day leaves `missing`.
/// Gives (minute after `from`, day) of each build.
fn run(plan: &mut Plan, from: DateTime<Utc>, minutes: i64, missing: &mut Vec<DayJob>) -> Vec<(i64, u32)> {
    let mut built = Vec::new();
    for m in 0..=minutes {
        let now = from + chrono::TimeDelta::minutes(m);
        if !plan.may_run(now) {
            assert_eq!(plan.next(now, missing), None, "minute {m}: may_run is false, so no slot is open");
            continue;
        }
        if let Some(j) = plan.next(now, missing) {
            missing.retain(|x| *x != j);
            built.push((m, chrono::Datelike::day(&j.1)));
        }
    }
    built
}

#[test]
fn catch_up_of_five_days_builds_none_in_the_first_10_minutes_then_one_per_5_minutes_newest_first() {
    let start = at(10, 12, 0);
    let mut plan = Plan::new(start);
    let mut missing: Vec<DayJob> = (5..10).rev().map(job).collect();
    let built = run(&mut plan, start, 40, &mut missing);
    assert_eq!(built, vec![(10, 9), (15, 8), (20, 7), (25, 6), (30, 5)]);
    assert!(missing.is_empty());
}

#[test]
fn the_day_that_ended_is_built_10_minutes_after_midnight_and_never_before() {
    // Running since 23:00: the day 03-10 is built at 00:10, not by catch-up at 00:00.
    let start = at(10, 23, 0);
    let mut plan = Plan::new(start);
    let mut missing = Vec::new();
    assert!(run(&mut plan, start, 59, &mut missing).is_empty(), "today is never built");
    let mut missing = vec![job(10)];
    assert_eq!(run(&mut plan, at(11, 0, 0), 20, &mut missing), vec![(10, 10)]);
}

#[test]
fn a_failed_day_is_tried_three_times_and_a_day_with_no_data_once() {
    let start = at(10, 12, 0);
    let mut plan = Plan::new(start);
    let missing = vec![job(9), job(8)];
    let mut tries = Vec::new();
    for m in (10..=60).step_by(5) {
        if let Some(j) = plan.next(start + chrono::TimeDelta::minutes(m), &missing) {
            tries.push(chrono::Datelike::day(&j.1));
            if j == job(9) { plan.failed(&j) } else { plan.empty(&j) }
        }
    }
    assert_eq!(tries, vec![9, 9, 9, 8]);
}

#[test]
fn a_clock_step_back_across_midnight_builds_no_day_that_has_not_ended() {
    // Running since noon; the clock reads 23:50 to 00:05 (also after a step back): the day 03-10
    // has files, but it is built only from 00:10 on 03-11.
    let mut plan = Plan::new(at(10, 12, 0));
    let mut missing = vec![job(10)];
    assert!(run(&mut plan, at(10, 23, 50), 15, &mut missing).is_empty());
    assert_eq!(missing, vec![job(10)]);
}

#[test]
fn the_session_service_functions_fit_the_builder_that_the_binary_installs() {
    let b = DailyBuilder { missing: lw_session::daily::missing, build: lw_session::daily::build_and_write };
    let data = tempfile::tempdir().unwrap();
    assert!((b.missing)(data.path(), NaiveDate::from_ymd_opt(2026, 3, 10).unwrap()).is_empty());
}
