//! Task 0427 part a2: the report part and the `report` trigger (ADR 0018 D2 rules 2 and 4).

use super::*;
use crate::model::daily_summary::{DAILY_SCHEMA_VERSION, DailyBlame, DailyTrust};
use crate::model::{EvidenceIndex, EvidenceStatus, Stream, Verdict};
use chrono::TimeZone;

fn t(h: u32, m: u32, s: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, h, m, s).unwrap()
}

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()
}

fn incident(start: DateTime<Utc>, secs: i64, path: &str, cut_at_end: bool) -> DailyOutage {
    DailyOutage {
        start,
        end: start + TimeDelta::seconds(secs),
        kind: "network".into(),
        verdict: Verdict::WifiProblem,
        attribution: "network".into(),
        confidence: "high".into(),
        paths: vec![path.into()],
        cut_at_start: false,
        cut_at_end,
        canary: None,
        blinds: Vec::new(),
    }
}

fn summary(outages: Vec<DailyOutage>) -> DailySummary {
    DailySummary {
        v: DAILY_SCHEMA_VERSION,
        day: day(),
        session: "s1".into(),
        generator: "test".into(),
        complete: true,
        paths: vec![],
        outages,
        outages_more: 0,
        blame: DailyBlame::default(),
        worst_hours: vec![],
        trust: DailyTrust::default(),
        monitor_gaps_s: 0,
        readiness: None,
    }
}

/// An index entry as the store adds it: the window is onset - 120 s to end + 60 s (mark: + 60 s).
fn entry(kind: EvidenceKind, onset: DateTime<Utc>, end: DateTime<Utc>, paths: &[&str]) -> EvidenceEntry {
    let to = if kind == EvidenceKind::Mark { onset } else { end } + TimeDelta::seconds(60);
    EvidenceEntry {
        key: format!("{}-{}", kind.as_str(), onset.format("%Y%m%dT%H%M%SZ")),
        kind,
        from: onset - TimeDelta::seconds(120),
        to,
        onset,
        paths: paths.iter().map(|p| p.to_string()).collect(),
        status: EvidenceStatus::Written,
        reason: None,
        bytes: None,
        written_at: None,
        over_target: false,
        network_caused: None,
        report: None,
        report_state: ReportState::NotMade,
    }
}

#[test]
fn an_entry_matches_the_incident_of_its_paths_with_the_largest_overlap() {
    let a = incident(t(10, 0, 0), 30, "wlo1", false);
    let b = incident(t(10, 0, 20), 300, "wlo1", false);
    let c = incident(t(10, 0, 0), 600, "eth0", false);
    let outages = [a.clone(), b.clone(), c];
    let e = entry(EvidenceKind::Outage, t(10, 0, 5), t(10, 4, 0), &["wlo1"]);
    assert_eq!(match_entry(&e, &outages), Some(&b), "eth0 shares no path; b overlaps more");
    let tie = [incident(t(10, 0, 0), 10, "wlo1", false), incident(t(10, 0, 30), 10, "wlo1", false)];
    let e = entry(EvidenceKind::Outage, t(10, 0, 0), t(10, 0, 40), &["wlo1"]);
    assert_eq!(match_entry(&e, &tie).map(|o| o.start), Some(t(10, 0, 0)), "a tie: the earliest start");
}

#[test]
fn a_mark_matches_the_incident_that_holds_it_or_one_within_30_s() {
    let outages = [incident(t(10, 0, 0), 60, "wlo1", false), incident(t(11, 0, 0), 60, "eth0", false)];
    let m = |at| entry(EvidenceKind::Mark, at, at, &[]);
    assert_eq!(match_entry(&m(t(11, 0, 30)), &outages).map(|o| o.start), Some(t(11, 0, 0)), "no path condition");
    assert_eq!(match_entry(&m(t(10, 1, 30)), &outages).map(|o| o.start), Some(t(10, 0, 0)), "30 s after the end");
    assert_eq!(match_entry(&m(t(10, 1, 31)), &outages), None);
}

#[test]
fn the_report_trigger_skips_an_overlapped_incident_and_an_open_one() {
    let overlapped = incident(t(10, 0, 0), 60, "wlo1", false);
    let short = incident(t(12, 0, 0), 3, "wlo1", false);
    let open = incident(t(23, 50, 0), 600, "wlo1", true);
    let s = summary(vec![overlapped.clone(), short.clone(), open.clone()]);
    let live = [entry(EvidenceKind::Outage, t(10, 0, 30), t(10, 2, 0), &["wlo1"])];
    let starts = |v: Vec<&DailyOutage>| v.into_iter().map(|o| o.start).collect::<Vec<_>>();
    // The live watch holds the onset of the open incident: it is skipped.
    assert_eq!(starts(report_candidates(&s, &live, &[], Some(t(23, 50, 4)))), vec![short.start]);
    // A head file of it: skipped too.
    assert_eq!(starts(report_candidates(&s, &live, &[t(23, 50, 4)], None)), vec![short.start]);
    // A run that stopped with no head file: the cut incident is not open, it gets its trigger.
    assert_eq!(starts(report_candidates(&s, &live, &[], None)), vec![short.start, open.start]);
}

/// A data dir with one session `s1`: a samples file of the day, the summary and an index.
fn session(s: &DailySummary, entries: Vec<EvidenceEntry>) -> (tempfile::TempDir, PathBuf) {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path().join("s1");
    std::fs::create_dir_all(dir.join("evidence")).unwrap();
    let meta = crate::store::synth::meta("s1", t(0, 0, 0));
    std::fs::write(dir.join(crate::store::META_FILE), serde_json::to_vec(&meta).unwrap()).unwrap();
    let idx = EvidenceIndex { entries, ..Default::default() };
    std::fs::write(dir.join("evidence/index.json"), serde_json::to_vec(&idx).unwrap()).unwrap();
    std::fs::write(dir.join(crate::store::stream_file_name(Stream::Samples, day())), "").unwrap();
    crate::daily::write(&dir, s).unwrap();
    (data, dir)
}

/// ADR 0018 D2 rule 4: an outage that starts at 23:59 and ends after the job of its day comes as a
/// late `not_made` entry; its day is a late day while the day file exists; the run of the job for
/// that day fills it once, and then the day is no longer late.
#[test]
fn an_outage_across_midnight_gets_its_part_from_one_more_job_of_its_day() {
    let s = summary(vec![incident(t(23, 59, 0), 1_200, "wlo1", true)]);
    let late = entry(EvidenceKind::Outage, t(23, 59, 2), t(23, 59, 2) + TimeDelta::seconds(1_200), &["wlo1"]);
    let (data, dir) = session(&s, vec![late]);
    let today = day() + TimeDelta::days(2);
    assert_eq!(late_jobs(data.path(), today), vec![(dir.clone(), day())], "the late entry queues its day");
    assert_eq!(late_jobs(data.path(), day()), vec![], "never the day itself or a later one");
    let triggers = after_summary(&dir, day(), None).unwrap();
    assert!(triggers.is_empty(), "the late entry overlaps the incident: no report trigger");
    let e = ev::entries(&dir).remove(0);
    assert_eq!((e.report_state, e.report.map(|p| p.incident_start), e.network_caused), (ReportState::Made, Some(t(23, 59, 0)), Some(true)));
    assert_eq!(late_jobs(data.path(), today), vec![], "filled once: the day is no longer late");
}

/// The day files are gone: the entry stays `not_made` (the reader says "not summarized").
#[test]
fn a_late_day_without_day_files_is_not_queued() {
    let s = summary(vec![]);
    let (data, dir) = session(&s, vec![entry(EvidenceKind::Mark, t(9, 0, 0), t(9, 0, 0), &[])]);
    std::fs::remove_file(dir.join(crate::store::stream_file_name(Stream::Samples, day()))).unwrap();
    assert_eq!(late_jobs(data.path(), day() + TimeDelta::days(2)), vec![]);
}

/// D2 rule 2: a report incident with no bundle gets a `report` trigger with the window input of
/// an outage and `network_caused` from the report attribution.
#[test]
fn a_short_incident_with_no_bundle_gets_a_report_trigger() {
    let s = summary(vec![incident(t(12, 0, 0), 3, "wlo1", false)]);
    let (_data, dir) = session(&s, vec![]);
    let triggers = after_summary(&dir, day(), None).unwrap();
    assert_eq!(triggers.len(), 1);
    let tr = &triggers[0];
    assert_eq!(
        (tr.kind, tr.onset, tr.paths.clone(), tr.network_caused),
        (EvidenceKind::Report, t(12, 0, 0), vec!["wlo1".to_string()], Some(true))
    );
}

#[test]
fn a_mark_with_no_incident_near_is_no_incident() {
    let s = summary(vec![incident(t(10, 0, 0), 60, "wlo1", false)]);
    let m = entry(EvidenceKind::Mark, t(15, 0, 0), t(15, 0, 0), &[]);
    let f = fills(&s, &[m]);
    assert_eq!((f[0].part.clone(), f[0].network_caused), (None, None));
}

/// Review 0428 r1 f1 (AGENTS rule 2): three short incidents with no bundle give three `report`
/// entries. Each takes its part from the summary that named it, so the day is analysed once by the
/// daily job and is never queued again as a late day.
#[test]
fn a_day_with_three_report_incidents_gives_one_analysis_run() {
    let s = summary(vec![
        incident(t(9, 0, 0), 3, "wlo1", false),
        incident(t(12, 0, 0), 4, "wlo1", false),
        incident(t(15, 0, 0), 5, "eth0", false),
    ]);
    let (data, dir) = session(&s, vec![]);
    let runs_of_the_daily_job = 1;
    let triggers = after_summary(&dir, day(), None).unwrap();
    assert_eq!(triggers.len(), 3);
    for tr in &triggers {
        ev::add_entry_for_test(&dir, tr, t(23, 59, 0) + TimeDelta::hours(1)).unwrap();
    }
    for today in [day() + TimeDelta::days(1), day() + TimeDelta::days(2)] {
        let runs = runs_of_the_daily_job + late_jobs(data.path(), today).len();
        assert_eq!(runs, 1, "the report entries queue no second analysis of their day ({today})");
    }
    let parts: Vec<_> = ev::entries(&dir).into_iter().map(|e| (e.kind, e.report_state, e.report.map(|p| p.incident_start))).collect();
    let made = |h| (EvidenceKind::Report, ReportState::Made, Some(t(h, 0, 0)));
    assert_eq!(parts, vec![made(9), made(12), made(15)], "each entry has the part of its own incident");
}

/// Task 0432: the report part takes the blinds of the summary; a summary without them gives none.
#[test]
fn the_report_part_takes_the_blinds_of_the_incident() {
    let mut blinded = incident(t(10, 0, 0), 60, "wlo1", false);
    blinded.attribution = "inconclusive".into();
    blinded.blinds = vec!["busy_channel".into()];
    let plain = incident(t(12, 0, 0), 60, "wlo1", false);
    let s = summary(vec![blinded, plain]);
    let entries = [
        entry(EvidenceKind::Outage, t(10, 0, 0), t(10, 1, 0), &["wlo1"]),
        entry(EvidenceKind::Outage, t(12, 0, 0), t(12, 1, 0), &["wlo1"]),
    ];
    let parts: Vec<Vec<String>> = fills(&s, &entries).into_iter().map(|f| f.part.map(|p| p.blinds).unwrap_or_default()).collect();
    assert_eq!(parts, vec![vec!["busy_channel".to_string()], vec![]]);
}

/// Task 0555: the line of report parts that cannot be stored names the session by its time stamp.
#[test]
fn report_parts_that_cannot_be_stored_are_named_by_the_stamp() {
    use crate::evidence::log_tests::{SESSION, assert_stamp_only, capture};
    let s = summary(vec![incident(t(12, 0, 0), 3, "wlo1", false)]);
    let (data, dir) = session(&s, vec![entry(EvidenceKind::Report, t(12, 0, 0), t(12, 0, 3), &["wlo1"])]);
    let named = data.path().join(SESSION);
    std::fs::rename(&dir, &named).unwrap();
    std::fs::create_dir(named.join("evidence/index.json.tmp")).unwrap(); // the write of the index fails
    let (lines, _g) = capture::capture();
    late_jobs(data.path(), day() + TimeDelta::days(2));
    assert_stamp_only(&lines, data.path(), "cannot store the report parts");
}
