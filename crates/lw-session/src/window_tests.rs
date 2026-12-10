//! Task 0326 round 2b (ADR 0013 D4, D5): the analysis window and the start of the kept data.

use super::*;
use crate::analyze::attribution::{BlindCause, Confidence, Element};
use crate::model::*;
use crate::store::synth::{self, SynthSession};
use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};

/// Day 1 of the synthetic sessions, 23:40 UTC.
fn at(second: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 23, 40, 0).unwrap() + Duration::seconds(second)
}

fn day2() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, 2).unwrap()
}

fn midnight() -> DateTime<Utc> {
    day2().and_hms_opt(0, 0, 0).unwrap().and_utc()
}

fn sample(iface: &str, role: IfaceRole, bad: bool) -> Record {
    let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let s = serde_json::json!({
        "iface": iface, "role": role, "link": link, "net": {"ok": if bad { 0 } else { 3 }, "of": 3},
        "gw": {"ok": !bad}, "rx_delta": 0, "tx_delta": 0, "speedtest_active": false,
        "state": if bad { PathState::LanDown } else { PathState::Ok },
    });
    Record::Sample(serde_json::from_value(s).unwrap())
}

/// 40 minutes of two paths over midnight (day 1 23:40 to day 2 00:20). The Wi-Fi path is down
/// from 23:50 to 00:10, so the outage runs over the start of day 2. `extra` adds records at a second.
fn session(data: &Path, name: &str, extra: &dyn Fn(i64) -> Vec<Record>) -> std::path::PathBuf {
    let mut s = SynthSession::create(data, &synth::meta(name, at(0)), at(0)).unwrap();
    for second in 0..2400 {
        let mut recs = vec![sample("wlo1", IfaceRole::Wifi, (600..1800).contains(&second)), sample("eth0", IfaceRole::Ethernet, false)];
        recs.extend(extra(second));
        s.write(at(second), recs);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    dir
}

fn no_extra(_: i64) -> Vec<Record> {
    Vec::new()
}

fn windowed(dir: &Path, from: NaiveDate) -> SessionResult {
    let mut live = LiveSession::open_from(dir, LoadOpts::default(), Some(from)).unwrap();
    live.refresh();
    live.report()
}

fn wifi_episode(r: &SessionResult) -> &crate::analyze::Episode {
    r.report.episodes.iter().find(|e| e.iface == "wlo1").expect("the Wi-Fi outage")
}

fn kept_lines(r: &SessionResult) -> usize {
    r.report.monitor_gaps.iter().filter(|l| l.contains("kept data starts")).count()
}

#[test]
fn an_outage_that_runs_at_the_window_start_is_cut_blinded_and_at_most_medium() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path(), "s", &no_extra);
    let r = windowed(&dir, day2());
    assert_eq!(r.report.kept_from, Some(midnight()));
    let ep = wifi_episode(&r);
    assert_eq!(ep.start, midnight(), "the episode starts at the first kept tick");
    let blind = ep.finding.blinded.iter().find(|b| b.by == BlindCause::MonitorGap).expect("the monitor_gap blind");
    assert_eq!(blind.element, Element::Timing);
    assert_eq!(blind.msg.code, "b_data_kept_from", "it names the kept start, not a restart");
    assert!(ep.finding.confidence <= Confidence::Medium, "{:?}", ep.finding.confidence);
    // One line and one finding name the start; no restart line and no session-wide gap blind.
    assert_eq!(kept_lines(&r), 1, "{:?}", r.report.monitor_gaps);
    assert!(!r.report.monitor_gaps.iter().any(|l| l.contains("monitor was not running")), "{:?}", r.report.monitor_gaps);
    assert!(!r.report.session_blinds.iter().any(|b| b.by == BlindCause::MonitorGap));
    let f = r.report.findings_msg.iter().find(|m| m.code == "f_data_kept_from").expect("the finding");
    assert_eq!(f.args.get("rule").map(String::as_str), Some("window"));
    // It is counted once, in the window: the outage of day 1 is not joined with it.
    assert_eq!(r.report.episodes.iter().filter(|e| e.iface == "wlo1").count(), 1);
}

#[test]
fn nothing_is_cut_without_a_window_or_a_deletion() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path(), "s", &no_extra);
    // (row, report)
    let mut whole = LiveSession::open(&dir, LoadOpts::default()).unwrap();
    whole.refresh();
    let first_day = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
    let rows = [
        ("full load", load(&dir, &LoadOpts::default()).unwrap()),
        ("live session without a window", whole.report()),
        ("a window that starts on the first day", windowed(&dir, first_day)),
    ];
    for (row, r) in rows {
        assert_eq!(r.report.kept_from, None, "{row}");
        assert_eq!(kept_lines(&r), 0, "{row}");
        assert!(!r.report.findings_msg.iter().any(|m| m.code == "f_data_kept_from"), "{row}");
        let ep = wifi_episode(&r);
        assert_eq!(ep.start, at(600), "{row}");
        assert!(!ep.finding.blinded.iter().any(|b| b.by == BlindCause::MonitorGap), "{row}");
    }
}

#[test]
fn deleted_days_are_named_with_the_rule_of_the_retention_event_only_where_retention_ran() {
    let data = tempfile::tempdir().unwrap();
    // The pass at 00:15 of day 2 deleted day 1 by age (a test can delete what is not old), and
    // an evidence bundle with its onset on day 1 by the budget: a bundle row does not name the rule
    // of the deleted days (review b11 r3).
    let deletion = |second: i64| {
        if second != 2100 {
            return Vec::new();
        }
        let row = |rule, bundle| RetentionDeletion {
            session: "s".into(),
            day: NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
            rule,
            bytes: 1,
            bundle,
        };
        let ev = RetentionEvent {
            clock: RetentionClock::Stable,
            since: None,
            until: None,
            ahead_days: None,
            age_backlog_days: 0,
            deleted: vec![row(RetentionRule::Age, false), row(RetentionRule::Budget, true)],
            over_budget_bytes: Some(400 * 1024 * 1024),
            ahead_at: None,
        };
        vec![Record::Event(EventKind::Retention(ev))]
    };
    let dir = session(data.path(), "s", &deletion);
    for f in store::list_stream_files(&dir).unwrap().into_iter().filter(|f| f.day < day2()) {
        std::fs::remove_file(f.path).unwrap();
    }
    let before = load(&dir, &LoadOpts::default()).unwrap();
    assert_eq!(before.report.kept_from, None, "no state file: retention never ran, nothing was deleted");
    std::fs::write(data.path().join(".retention-state.json"), "{}").unwrap();
    let r = load(&dir, &LoadOpts::default()).unwrap();
    assert_eq!(r.report.kept_from, Some(midnight()));
    let f = r.report.findings_msg.iter().find(|m| m.code == "f_data_kept_from").expect("the finding");
    assert_eq!(f.args.get("rule").map(String::as_str), Some("age"));
    assert!(wifi_episode(&r).finding.blinded.iter().any(|b| b.by == BlindCause::MonitorGap));
    assert!(
        r.report.findings_msg.iter().any(|m| m.code == "f_retention_over_budget" && m.args.get("mib").map(String::as_str) == Some("400"))
    );
    assert_eq!(kept_lines(&r), 1);
}

#[test]
fn the_last_retention_event_says_why_age_deletion_waits() {
    let ev = |clock, backlog, ahead: Option<u32>| RetentionEvent {
        clock,
        since: Some(at(0)),
        until: Some(at(60)),
        ahead_days: ahead,
        age_backlog_days: backlog,
        deleted: Vec::new(),
        over_budget_bytes: None,
        ahead_at: ahead.map(|_| at(0)),
    };
    // (row, event, finding code)
    let rows = [
        ("clock not in sync", ev(RetentionClock::Unsynced, 4, None), Some("f_retention_age_waits")),
        ("after a step", ev(RetentionClock::Hold, 4, None), Some("f_retention_age_waits_hold")),
        ("a new clock with old days", ev(RetentionClock::Suspect, 4, None), Some("f_retention_age_waits_slow")),
        ("a new clock with no old day", ev(RetentionClock::Suspect, 0, None), None),
        ("ahead of the data", ev(RetentionClock::Stable, 4, Some(40)), Some("f_retention_age_waits_ahead")),
        ("stable: full speed", ev(RetentionClock::Stable, 4, None), None),
    ];
    for (row, e, want) in rows {
        let data = tempfile::tempdir().unwrap();
        let rec = move |second: i64| if second == 5 { vec![Record::Event(EventKind::Retention(e.clone()))] } else { Vec::new() };
        let dir = session(data.path(), "s", &rec);
        let r = load(&dir, &LoadOpts::default()).unwrap();
        let got: Vec<&str> = r.report.findings_msg.iter().map(|m| m.code.as_str()).filter(|c| c.starts_with("f_retention")).collect();
        assert_eq!(got, want.into_iter().collect::<Vec<_>>(), "{row}");
    }
}

#[test]
fn a_long_continuous_session_shows_the_kept_start_not_the_30_day_limit() {
    use crate::analyze::{coverage_limits, to_markdown};
    let data = tempfile::tempdir().unwrap();
    // 40 days, one tick per 10 minutes (the length matters, not the tick rate).
    let mut s = SynthSession::create(data.path(), &synth::meta("long", at(0)), at(0)).unwrap();
    for i in 0..40 * 144 {
        s.write(at(i * 600), vec![sample("eth0", IfaceRole::Ethernet, false)]);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let long = |r: &SessionResult| coverage_limits(&r.report).iter().any(|m| m.code == "sb_long_session");
    // Control: the whole session read at once has the 30-day line (R4, docs/LIMITS.md).
    assert!(long(&load(&dir, &LoadOpts::default()).unwrap()), "the control has the R4 line");
    // Continuous mode reads the window of 7 days: the kept start instead of the R4 line.
    let from = crate::window::first_day((at(0) + Duration::days(40)).date_naive(), 7);
    let r = windowed(&dir, from);
    assert!(!long(&r));
    assert_eq!(r.report.kept_from, Some(from.and_hms_opt(0, 0, 0).unwrap().and_utc()));
    let md = to_markdown(&r.report);
    assert!(md.contains("kept data starts (window)"), "{md}");
    assert!(md.contains("Incidents from"), "{md}");
    assert!(!md.contains("longer than 30 days"), "{md}");
}

/// Review r1 f4: each path has its own write time. Both paths are down at the window start; the
/// Ethernet sample is written half a second after the Wi-Fi one. Both outages are cut, and the
/// Markdown marks both rows ("before", ">=").
#[test]
fn every_path_down_at_the_window_start_is_marked_cut_in_the_markdown() {
    let data = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(data.path(), &synth::meta("two", at(0)), at(0)).unwrap();
    for second in 0..2400 {
        let bad = (600..1800).contains(&second);
        s.write(at(second), vec![sample("wlo1", IfaceRole::Wifi, bad)]);
        s.write(at(second) + Duration::milliseconds(500), vec![sample("eth0", IfaceRole::Ethernet, bad)]);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let r = windowed(&dir, day2());
    for iface in ["wlo1", "eth0"] {
        let ep = r.report.episodes.iter().find(|e| e.iface == iface).expect(iface);
        assert!(ep.finding.blinded.iter().any(|b| b.msg.code == "b_data_kept_from"), "{iface}: {:?}", ep.finding.blinded);
    }
    let md = crate::analyze::to_markdown(&r.report);
    let rows: Vec<&str> = md.lines().filter(|l| l.starts_with("| before ")).collect();
    assert_eq!(rows.len(), 2, "{md}");
    assert!(rows.iter().all(|l| l.contains("| >= ")), "{rows:?}");
}

/// Review r1 f9: the last `retention` event is older than the window. The saved retention state of
/// the data folder still names the over-budget fact in the windowed report.
#[test]
fn the_windowed_report_takes_the_retention_facts_from_the_saved_state() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path(), "s", &|_| Vec::new());
    let over = |r: &SessionResult| {
        r.report.findings_msg.iter().any(|m| m.code == "f_retention_over_budget" && m.args.get("mib").map(String::as_str) == Some("400"))
    };
    assert!(!over(&windowed(&dir, day2())), "no saved state: no retention finding");
    let state = serde_json::json!({
        "v": 1, "boot_id": "b", "wall": midnight(), "boot_s": 10, "synced": true, "clock": "stable",
        "since_boot_s": 0, "since_wall": at(0), "hold_left_s": 0, "pre_step_newest_day": null,
        "ahead": null, "last_newest_day": null, "age_backlog_days": 0, "over_budget_bytes": 400u64 * 1024 * 1024,
    });
    std::fs::write(data.path().join(".retention-state.json"), state.to_string()).unwrap();
    assert!(over(&windowed(&dir, day2())), "the saved state was not read");
}
