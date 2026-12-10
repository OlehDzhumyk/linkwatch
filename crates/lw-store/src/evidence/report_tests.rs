//! Task 0427 part a2: the `mark` day limit, two marks in one second, and the store side of the
//! report part (ADR 0018 D2 rules 2 and 4).

use super::redact_tests::{planted_session, t0};
use super::*;
use crate::model::{EvidenceStatus, ReportPart, ReportState, Verdict};

fn mark(at: DateTime<Utc>) -> Trigger {
    Trigger { kind: EvidenceKind::Mark, onset: at, end: at, paths: vec![], network_caused: None, live: None }
}

fn entry_of(dir: &Path, key: &str) -> crate::model::EvidenceEntry {
    index::read(dir).unwrap().entries.into_iter().find(|e| e.key == key).unwrap()
}

/// Canary-mark-and-stats.md 1.1 rule 4: after 50 mark bundles of a UTC day the next mark is in the
/// index with `mark_limit` and no file (a log line says so); the next day has its own limit.
#[test]
fn the_mark_day_limit_drops_the_next_mark_bundle() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "live");
    index::update(&dir, |i| {
        for n in 0..MARK_BUNDLES_PER_DAY {
            let key = index::add_pending(i, &dir, &mark(t0() - TimeDelta::hours(11) + TimeDelta::minutes(n as i64)));
            index::finish(i, &key, &index::Outcome::Written { bytes: 100, over_target: false }, t0());
        }
    })
    .unwrap();
    process(&dir, &mark(t0()), t0() + TimeDelta::seconds(60), false).unwrap();
    let e = entry_of(&dir, "mark-20260301T120000Z");
    assert_eq!((e.status, e.reason), (EvidenceStatus::NotWritten, Some(NotWrittenReason::MarkLimit)));
    assert!(!dir.join(EVIDENCE_DIR).join("mark-20260301T120000Z.json.gz").exists());
    // An outage of the same day is not a mark: the mark limit does not touch it.
    process(&dir, &redact_tests::outage(t0(), 10), t0() + TimeDelta::seconds(70), false).unwrap();
    assert_eq!(entry_of(&dir, "outage-20260301T120000Z").status, EvidenceStatus::Written);
}

/// ADR 0018 D1 rule 1: two marks in the same second get `-2`; both are written.
#[test]
fn two_marks_in_one_second_get_two_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "live");
    process(&dir, &mark(t0()), t0() + TimeDelta::seconds(60), false).unwrap();
    process(&dir, &mark(t0() + TimeDelta::milliseconds(400)), t0() + TimeDelta::seconds(61), false).unwrap();
    let keys: Vec<_> = index::read(&dir).unwrap().entries.into_iter().map(|e| (e.key, e.status)).collect();
    let k = "mark-20260301T120000Z";
    assert_eq!(keys, vec![(k.to_string(), EvidenceStatus::Written), (format!("{k}-2"), EvidenceStatus::Written)]);
}

fn part() -> ReportPart {
    ReportPart {
        verdict: Verdict::WifiProblem,
        attribution: "network".into(),
        confidence: "high".into(),
        blinds: vec![],
        incident_start: t0(),
    }
}

/// D2 rule 4: the job stores `made` with the part, or `no_incident`; a made part is never
/// overwritten; the match day of a `not_made` entry is a late day until it is filled.
#[test]
fn report_parts_fill_only_not_made_entries_and_end_the_late_day() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "live");
    process(&dir, &redact_tests::outage(t0(), 10), t0() + TimeDelta::seconds(70), false).unwrap();
    process(&dir, &mark(t0() + TimeDelta::hours(1)), t0() + TimeDelta::hours(2), false).unwrap();
    assert_eq!(late_days(&dir), vec![t0().date_naive()]);
    let fills = [
        ReportFill { key: "outage-20260301T120000Z".into(), part: Some(part()), network_caused: Some(true) },
        ReportFill { key: "mark-20260301T130000Z".into(), part: None, network_caused: None },
    ];
    set_report_parts(&dir, &fills).unwrap();
    let o = entry_of(&dir, "outage-20260301T120000Z");
    assert_eq!((o.report_state, o.report, o.network_caused), (ReportState::Made, Some(part()), Some(true)));
    assert_eq!(entry_of(&dir, "mark-20260301T130000Z").report_state, ReportState::NoIncident);
    assert!(late_days(&dir).is_empty(), "no not_made entry is left");
    let again = [ReportFill { key: "outage-20260301T120000Z".into(), part: None, network_caused: None }];
    set_report_parts(&dir, &again).unwrap();
    assert_eq!(entry_of(&dir, "outage-20260301T120000Z").report_state, ReportState::Made, "a made part stays");
}

/// Task 0489 (release quality review): a 70 s live outage with a healthy canary was sent as
/// network-caused, but the report has no episode then (`no_incident`): the entry no longer says
/// `network_caused`, so the index and `/api/sessions/{id}/evidence` give `null`. A made part keeps
/// the value of the report.
#[test]
fn no_incident_clears_the_live_network_caused() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "live");
    let live = Trigger { network_caused: Some(true), ..redact_tests::outage(t0(), 70) };
    process(&dir, &live, t0() + TimeDelta::seconds(130), false).unwrap();
    let key = "outage-20260301T120000Z";
    assert_eq!(entry_of(&dir, key).network_caused, Some(true), "the live value is stored first");
    set_report_parts(&dir, &[ReportFill { key: key.into(), part: None, network_caused: None }]).unwrap();
    let e = entry_of(&dir, key);
    assert_eq!((e.report_state, e.network_caused), (ReportState::NoIncident, None));
}
