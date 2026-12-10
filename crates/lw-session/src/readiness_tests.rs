//! Task 0461: the readiness of the run that holds a time.

use super::*;
use chrono::{Duration, TimeZone};

fn t(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap() + Duration::seconds(s)
}

fn env(s: i64, kind: EventKind) -> Envelope {
    Envelope { v: crate::model::SCHEMA_VERSION, run: String::new(), seq: s.unsigned_abs(), ts: t(s), mono_ns: 0, rec: Record::Event(kind) }
}

fn start(s: i64) -> Envelope {
    env(s, EventKind::Start { version: "x".into(), gap_s: None, boot_id: String::new(), prev_boot_id: None })
}

fn level(s: i64, level: StartReadiness) -> Envelope {
    env(s, EventKind::Readiness { level })
}

fn runs(lines: &[Envelope]) -> Runs {
    let mut r = Runs::default();
    lines.iter().for_each(|e| r.push(e));
    r
}

/// The hard cases of the brief, one row each: (case, lines, time asked, level).
#[test]
fn the_level_belongs_to_the_run_that_holds_the_time() {
    use StartReadiness::{Go, NoGo};
    let two_runs = [start(0), level(5, Go), start(1_000), level(1_004, NoGo)];
    let rows: [(&str, &[Envelope], i64, Option<StartReadiness>); 9] = [
        ("restart: an outage between the two runs gets the first", &two_runs, 500, Some(Go)),
        ("restart: an outage after the second readiness gets the second", &two_runs, 2_000, Some(NoGo)),
        ("restart: after the second start, before its readiness: unknown", &two_runs, 1_002, None),
        ("an outage before the first readiness event: unknown", &two_runs, 3, None),
        ("an outage before the first start: unknown", &two_runs, -10, None),
        (
            "an old run with no readiness, then an upgrade: the old run stays unknown",
            &[start(0), start(1_000), level(1_004, Go)],
            500,
            None,
        ),
        (
            "a run with no readiness after a GO run: unknown, not the GO of the run before",
            &[start(0), level(5, Go), start(1_000)],
            2_000,
            None,
        ),
        ("a repeat of the check in one run: the newer level from its time on", &[start(0), level(5, NoGo), level(300, Go)], 400, Some(Go)),
        ("the same repeat: the first level before it", &[start(0), level(5, NoGo), level(300, Go)], 200, Some(NoGo)),
    ];
    for (case, lines, at, want) in rows {
        assert_eq!(runs(lines).at(t(at)), want, "{case}");
    }
}

/// Review 0435 r2 f6: when the start of the run was deleted, the level that an earlier daily
/// summary carries holds until the next start; nothing carried is unknown.
#[test]
fn the_carried_level_holds_only_before_the_first_start_read() {
    let mut r = runs(&[start(1_000)]);
    assert_eq!(r.at(t(500)), None, "nothing carried");
    r.prior = Some(StartReadiness::Go);
    assert_eq!(r.at(t(500)), Some(StartReadiness::Go));
    assert_eq!(r.at(t(1_500)), None, "a new run without its own readiness");
    r.prepend(vec![(t(-10), Mark::Start)]);
    assert_eq!(r.at(t(500)), None, "a start read in an earlier day ends the carried level");
}
