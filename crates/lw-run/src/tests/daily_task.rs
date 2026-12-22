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
fn the_day_that_ended_is_built_10_minutes_after_midnight_by_the_regular_slot() {
    // Running since 23:55: catch-up opens at 00:05, finds day 03-10 not ready (it ended less
    // than 10 min ago) and then rests for an hour. Only the regular slot can build it at 00:10.
    let start = at(10, 23, 55);
    let mut plan = Plan::new(start);
    let mut missing = vec![job(10)];
    assert_eq!(run(&mut plan, start, 25, &mut missing), vec![(15, 10)]);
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
fn a_clock_step_back_across_midnight_builds_no_day_that_has_not_ended_and_catch_up_goes_on() {
    let mut plan = Plan::new(at(10, 12, 0));
    // Forward: catch-up builds 03-09 at 00:00, finds nothing at 00:05 (rests until 01:05); the
    // regular slot builds 03-10 at 00:10.
    let mut missing = vec![job(10), job(9)];
    assert_eq!(run(&mut plan, at(11, 0, 0), 20, &mut missing), vec![(0, 9), (10, 10)]);
    // The clock steps back to 23:50 on 03-10. The day 03-10 (lines written again after the step)
    // has not ended: it waits for 00:10. Catch-up does not wait for its old times (00:00 + 5 min,
    // 01:05) to come again: it builds 03-08 at once.
    let mut missing = vec![job(10), job(8)];
    assert_eq!(run(&mut plan, at(10, 23, 50), 15, &mut missing), vec![(0, 8)]);
    assert_eq!(missing, vec![job(10)]);
}

#[test]
fn the_session_service_functions_fit_the_builder_that_the_binary_installs() {
    let b = DailyBuilder { missing: lw_session::daily::missing, build: lw_session::daily::build_and_write };
    let data = tempfile::tempdir().unwrap();
    assert!((b.missing)(data.path(), NaiveDate::from_ymd_opt(2026, 3, 10).unwrap()).is_empty());
}

/// Review 0454 f1: with no builder installed (as in this test binary), the task waits for the stop
/// and is never restarted: no `TaskRestart` event in the session.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_builder_the_task_waits_for_the_stop_and_writes_no_task_restart() {
    let _desk = crate::desk_lock::own_desk().await;
    use crate::config::{Config, IfaceConfig};
    use crate::model::{EventKind, Record, Stream};
    use std::net::Ipv4Addr;
    let d = tempfile::tempdir().unwrap();
    let mut cfg = Config {
        data_dir: d.path().to_path_buf(),
        interfaces: vec![IfaceConfig { name: "lo".into(), role: Some(IfaceRole::Ethernet) }],
        ..Default::default()
    };
    cfg.targets.isp_hop_auto = false;
    cfg.targets.internet = vec![Ipv4Addr::LOCALHOST.into()];
    cfg.targets.tcp = Vec::new();
    cfg.targets.dns_servers = vec![Ipv4Addr::LOCALHOST.into()];
    (cfg.speed.enabled, cfg.router.enabled, cfg.web.enabled) = (false, false, false);
    (cfg.intervals.scan_s, cfg.intervals.host_s) = (0, 0);
    let live = crate::live::Live::new();
    let mut feed = live.feed.subscribe();
    let (ctl, ctl_rx) = crate::control::channel();
    let (stop_tx, stop_rx) = tokio::sync::mpsc::channel(1);
    let run = tokio::spawn(crate::run_with(cfg, crate::RunOpts::default(), live.clone(), (ctl, ctl_rx), stop_rx, None));
    // `supervise` restarts an ended task after 1 s, then 2 s: 6 ticks of 1 s show at least two
    // restarts.
    let ticks = async {
        let mut got = 0;
        while got < 6 {
            match feed.recv().await {
                Ok(env) if matches!(env.rec, Record::Sample(_)) => got += 1,
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => panic!("the feed closed"),
            }
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(30), ticks).await.expect("no samples");
    let session = live.read(|s| s.session.clone()).expect("a session").session;
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();
    let restarts: Vec<String> = crate::store::read::iter(&d.path().join(&session), Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::TaskRestart { task, .. }) => Some(task),
            _ => None,
        })
        .collect();
    assert!(!restarts.contains(&"daily".to_string()), "restarts: {restarts:?}");
}
