//! The table of the retention plan (ADR 0013 D2, D3): each row names what is deleted and why.

use super::*;
use crate::model::RetentionRule::{Age, Budget, FreeSpace};
use chrono::{DateTime, TimeZone, Utc};

const MIB: u64 = 1024 * 1024;

fn d(n: u64) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().checked_add_days(Days::new(n)).unwrap()
}

fn day(session: &str, n: u64, bytes: u64) -> Day {
    Day { session: session.into(), day: d(n), disk: bytes, budget: bytes, claimed: false, session_last: d(0) }
}

/// `session_last` from the days of the row.
fn with_last(mut days: Vec<Day>) -> Vec<Day> {
    let all = days.clone();
    for x in &mut days {
        x.session_last = all.iter().filter(|y| y.session == x.session).map(|y| y.day).max().unwrap();
    }
    days
}

struct Row {
    name: &'static str,
    cfg: Retention,
    days: Vec<Day>,
    today: u64,
    newest: Option<u64>,
    incident: Option<DateTime<Utc>>,
    age: AgeLimit,
    free: Option<u64>,
    want: Vec<(&'static str, u64, RetentionRule)>,
    backlog: u32,
    over: Option<u64>,
}

fn age_cfg(days: u32) -> Retention {
    Retention { max_age_days: days, ..Retention::default() }
}

fn budget_cfg(bytes: u64) -> Retention {
    Retention { max_bytes: bytes, ..Retention::default() }
}

fn allow(days: u32) -> AgeLimit {
    AgeLimit { days, ..AgeLimit::default() }
}

fn base(name: &'static str, cfg: Retention, days: Vec<Day>) -> Row {
    Row { name, cfg, days, today: 100, newest: Some(100), incident: None, age: allow(10), free: None, want: vec![], backlog: 0, over: None }
}

fn old_and_live() -> Vec<Day> {
    vec![day("old", 60, 10), day("old", 61, 10), day("old", 62, 10), day("old", 80, 10), day("live", 99, 10), day("live", 100, 10)]
}

fn rows() -> Vec<Row> {
    clock_rows().into_iter().chain(protect_rows()).collect()
}

/// Age by the clock allowance, and the budget while age waits.
fn clock_rows() -> Vec<Row> {
    vec![
        Row {
            want: vec![("old", 60, Age), ("old", 61, Age)],
            backlog: 1,
            age: allow(2),
            ..base("age: days before reference - 30, oldest first, at most the allowance (suspect: 2)", age_cfg(30), old_and_live())
        },
        Row {
            want: vec![("old", 60, Age), ("old", 61, Age), ("old", 62, Age)],
            ..base("age in stable: the whole backlog up to 10 days", age_cfg(30), old_and_live())
        },
        Row {
            want: vec![("old", 60, Budget), ("old", 61, Budget)],
            backlog: 1,
            age: allow(0),
            ..base(
                "unsynced or hold: no age deletion, the budget still deletes (budget bytes = gz length)",
                Retention { max_age_days: 30, max_bytes: 45, ..Retention::default() },
                old_and_live(),
            )
        },
        Row {
            today: 100,
            newest: Some(105),
            want: vec![("live", 90, Age)],
            over: Some(40),
            ..base(
                "today, yesterday, a future day and the writer's day are never deleted, also over the budget",
                Retention { max_age_days: 1, max_bytes: 1, ..Retention::default() },
                vec![day("live", 90, 10), day("live", 95, 10), day("x", 99, 10), day("x", 100, 10), day("x", 105, 10)],
            )
        },
    ]
}

/// Protected and claimed days, open incidents, two sessions, the reference day, free space.
fn protect_rows() -> Vec<Row> {
    vec![
        Row {
            want: vec![("old", 61, Age)],
            ..base("a day whose file a compression claims is skipped", age_cfg(30), {
                let mut v = vec![day("old", 60, 10), day("old", 61, 10), day("live", 100, 10)];
                v[0].claimed = true;
                v
            })
        },
        Row {
            incident: Some(Utc.with_ymd_and_hms(2026, 3, 4, 0, 1, 0).unwrap()), // d(62), 00:01
            want: vec![("live", 60, Budget), ("other", 61, Budget), ("live", 64, Budget), ("live", 65, Budget)],
            over: Some(40),
            ..base(
                "an open incident keeps its days from 120 s before the onset, at most 3, in the live session only",
                budget_cfg(1),
                (60..=66).map(|n| day("live", n, 10)).chain([day("other", 61, 10)]).collect(),
            )
        },
        Row {
            want: vec![("a", 10, Budget), ("b", 10, Budget), ("b", 11, Budget)],
            ..base(
                "budget: oldest day first over two sessions; on the same day the session that stopped first",
                budget_cfg(30),
                vec![day("b", 30, 10), day("b", 11, 10), day("b", 10, 10), day("a", 12, 10), day("a", 10, 10), day("live", 100, 10)],
            )
        },
        Row {
            today: 400,
            want: vec![("old", 60, Age), ("old", 65, Age)],
            ..base(
                "clock wrong forward at open: the reference day is the newest day file + 1, nothing more is old",
                age_cfg(30),
                vec![day("old", 60, 10), day("old", 65, 10), day("old", 75, 10), day("x", 99, 10), day("live", 100, 10)],
            )
        },
        Row {
            today: 50,
            want: vec![("old", 10, Age)],
            ..base(
                "clock stepped back: the reference day is the clock's today, less is old",
                age_cfg(30),
                vec![day("old", 10, 10), day("old", 30, 10), day("live", 100, 10)],
            )
        },
        Row {
            free: Some(150 * MIB),
            want: vec![("old", 80, FreeSpace), ("old", 81, FreeSpace)],
            ..base(
                "free space below min_free_bytes: oldest unprotected days until min_free_bytes + 100 MiB",
                age_cfg(30),
                vec![day("old", 80, 100 * MIB), day("old", 81, 100 * MIB), day("old", 82, 100 * MIB), day("live", 100, 10)],
            )
        },
        Row {
            free: Some(250 * MIB),
            ..base("free space at min_free_bytes or more: nothing", age_cfg(30), vec![day("old", 80, 100 * MIB), day("live", 100, 10)])
        },
        Row { free: Some(0), ..base("retention off deletes nothing, also with no free space", Retention::default(), old_and_live()) },
        Row {
            over: Some(20),
            ..base(
                "a budget below the protected days keeps them and reports the bytes over",
                budget_cfg(5),
                vec![day("live", 99, 10), day("live", 100, 10)],
            )
        },
        Row {
            age: AgeLimit { days: 2, d0: Some(d(60)), keep_d0: true, ..AgeLimit::default() },
            want: vec![("old", 55, Age), ("old", 61, Age)],
            backlog: 1,
            ..base(
                "ahead: D0 is kept by age while the 7 stable days run",
                age_cfg(30),
                vec![day("old", 55, 10), day("old", 60, 10), day("old", 61, 10), day("live", 100, 10)],
            )
        },
    ]
}

#[test]
fn the_plan_table() {
    let mut failed = Vec::new();
    for row in rows() {
        if let Err(e) = std::panic::catch_unwind(|| check(&row)) {
            failed.push(format!("{}: {}", row.name, e.downcast_ref::<String>().cloned().unwrap_or_default()));
        }
    }
    assert!(failed.is_empty(), "{} rows failed:\n{}", failed.len(), failed.join("\n"));
}

/// One row: panics with the row name when the plan differs.
fn check(row: &Row) {
    let days = with_last(row.days.clone());
    let live_newest = days.iter().filter(|x| x.session == "live").map(|x| x.day).max();
    let input = Input {
        cfg: &row.cfg,
        min_free_bytes: 200 * MIB,
        days: &days,
        bundles: &[],
        other_bytes: 0,
        protect: Protect { today: d(row.today), live: "live", live_newest, incident: row.incident },
        newest: row.newest.map(d),
        age: row.age,
        free: row.free,
    };
    let p = plan(&input);
    let got: Vec<(String, NaiveDate, RetentionRule)> = p.delete.iter().map(|&(k, r)| (days[k].session.clone(), days[k].day, r)).collect();
    let want: Vec<(String, NaiveDate, RetentionRule)> = row.want.iter().map(|&(s, n, r)| (s.to_string(), d(n), r)).collect();
    assert_eq!(got, want, "{}", row.name);
    assert_eq!(p.age_backlog_days, row.backlog, "backlog: {}", row.name);
    assert_eq!(p.over_budget_bytes, row.over, "over budget: {}", row.name);
}

#[test]
fn the_reference_day_is_the_earlier_of_today_and_the_newest_day_plus_one() {
    assert_eq!(reference_day(d(400), Some(d(100))), d(101));
    assert_eq!(reference_day(d(50), Some(d(100))), d(50));
    assert_eq!(reference_day(d(50), None), d(50));
}
