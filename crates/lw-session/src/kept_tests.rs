//! Review 0326 r3 f1: the rule word of the kept-data line names the deletion of the last day file
//! before the kept start, not a later pass that deleted only bundles.

use super::*;
use crate::model::RetentionDeletion;
use crate::model::RetentionRule::{Age, Budget, BundleAge, BundleShare, FreeSpace};

fn day(n: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, n).unwrap()
}

fn midnight(n: u32) -> DateTime<Utc> {
    day(n).and_hms_opt(0, 0, 0).unwrap().and_utc()
}

/// One retention pass at second `seq` of day 10 with the deletions `(session, day, rule)`.
fn pass(seq: u64, rows: &[(&str, u32, RetentionRule)]) -> Envelope {
    let deleted =
        rows.iter().map(|&(session, n, rule)| RetentionDeletion { session: session.into(), day: day(n), rule, bytes: 1 }).collect();
    let ev = RetentionEvent {
        clock: RetentionClock::Stable,
        since: None,
        until: None,
        ahead_days: None,
        age_backlog_days: 0,
        deleted,
        over_budget_bytes: None,
        ahead_at: None,
    };
    let ts = midnight(10) + chrono::Duration::seconds(seq as i64);
    Envelope { v: SCHEMA_VERSION, run: "r".into(), seq, ts, mono_ns: 0, rec: Record::Event(EventKind::Retention(ev)) }
}

/// The rule word of the report of session `s`, whose kept data starts at day 10 after deleted days.
fn word(passes: &[Envelope]) -> (String, Vec<String>) {
    let cut = Cut { by: CutBy::Deleted, kept_from: midnight(10), session_start: midnight(1) };
    let mut k = Kept { cut: Some(cut), gap_s: 3600.0, pushed: true, session: "s".into(), deleted_by: None, last: None, state_dir: None };
    for env in passes {
        k.take(env);
    }
    let mut report = Report::default();
    k.apply(&mut report, FixedOffset::east_opt(0).unwrap());
    let f = report.findings_msg.iter().find(|m| m.code == "f_data_kept_from").expect("the finding");
    (f.args.get("rule").cloned().unwrap_or_default(), report.monitor_gaps)
}

#[test]
fn the_rule_word_comes_from_the_last_day_cut() {
    let age_cut = || pass(1, &[("s", 8, Age), ("s", 9, Age)]);
    let rows: Vec<(&str, Vec<Envelope>, &str)> = vec![
        ("one pass cuts days by age", vec![age_cut()], "age"),
        (
            "age, then a pass that deletes only a read bundle of an older onset by budget",
            vec![age_cut(), pass(2, &[("s", 3, Budget)])],
            "age",
        ),
        ("age, then a bundle with onset after the kept start by free space", vec![age_cut(), pass(2, &[("s", 11, FreeSpace)])], "age"),
        ("age, then bundles by share and by bundle age", vec![age_cut(), pass(2, &[("s", 5, BundleShare), ("s", 4, BundleAge)])], "age"),
        (
            "age, then a later pass cuts one more day by budget",
            vec![pass(1, &[("s", 7, Age), ("s", 8, Age)]), pass(2, &[("s", 2, BundleAge), ("s", 9, Budget)])],
            "budget",
        ),
        ("one pass: a bundle of the last day, then that day by age", vec![pass(1, &[("s", 9, FreeSpace), ("s", 9, Age)])], "age"),
        ("only another session lost days", vec![pass(1, &[("other", 9, Age)])], "retention"),
    ];
    let mut failed = Vec::new();
    for (name, passes, want) in rows {
        let (got, gaps) = word(&passes);
        if got != want || !gaps.iter().any(|l| l.contains(&format!("kept data starts ({want})"))) {
            failed.push(format!("{name}: got {got}, lines {gaps:?}"));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
