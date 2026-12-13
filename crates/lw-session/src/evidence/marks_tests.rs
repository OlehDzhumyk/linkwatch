//! Task 0428: the marks of a stored session and what linkwatch saw at each (design §1.3), from
//! the real session loader and the real report.

use super::marks::{MarkCache, MarkRow, mark_rows, marks};
use crate::model::*;
use crate::store::synth::{self, SynthSession};
use chrono::{DateTime, Duration, TimeZone, Utc};
use std::path::{Path, PathBuf};

const NOTE: &str = "call froze PLANTED-NOTE";

fn t(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap() + Duration::seconds(s)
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

fn mark(id: &str, at: i64, note: Option<&str>) -> EventKind {
    EventKind::Mark(Mark { id: id.into(), at: t(at), source: MarkSource::Web, note: note.map(Into::into), late: false })
}

/// 10 minutes of two paths at 1 s; Wi-Fi bad from 200 s to 259 s; the events `extra` at their second.
fn session(data: &Path, extra: &[(i64, EventKind)]) -> PathBuf {
    session_until(data, extra, 600)
}

/// [`session`] with samples up to `end` s.
fn session_until(data: &Path, extra: &[(i64, EventKind)], end: i64) -> PathBuf {
    let mut meta = synth::meta("m", t(0));
    meta.config = serde_json::json!({"intervals": {"probe_ms": 1000}});
    let mut s = SynthSession::create(data, &meta, t(0)).unwrap();
    s.write(t(0), vec![Record::Event(EventKind::Readiness { level: StartReadiness::Go })]);
    for second in 0..end {
        let bad = (200..260).contains(&second);
        let mut recs = vec![sample("wlo1", IfaceRole::Wifi, bad), sample("eth0", IfaceRole::Ethernet, false)];
        recs.extend(extra.iter().filter(|(at, _)| *at == second).map(|(_, e)| Record::Event(e.clone())));
        s.write(t(second), recs);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    dir
}

fn rows(dir: &Path) -> Vec<MarkRow> {
    let rep = crate::load(dir, &crate::LoadOpts::default()).unwrap().report;
    mark_rows(dir, &rep)
}

#[test]
fn a_mark_with_no_bad_tick_says_no_fault_and_a_mark_in_the_outage_names_its_incident() {
    let d = tempfile::tempdir().unwrap();
    let dir = session(d.path(), &[(100, mark("m-a", 100, Some(NOTE))), (231, mark("m-b", 230, None)), (400, mark("m-c", 185, None))]);
    let got: Vec<(String, String, Option<String>)> = rows(&dir).into_iter().map(|r| (r.id, r.outcome, r.incident)).collect();
    assert_eq!(
        got,
        vec![
            ("m-a".into(), "no_fault".into(), None),
            ("m-c".into(), "near_bad".into(), None),
            ("m-b".into(), "in_incident".into(), Some("wlo1-20260301T120320Z".into())),
        ],
        "time order of the mark time; the late mark (ago) at 185 s is 15 s before the outage"
    );
    let first = &rows(&dir)[0];
    assert_eq!(first.msg.text, "linkwatch saw no fault at this time.");
    assert_eq!(first.note.as_deref(), Some(NOTE), "the loader keeps the note for the owner");
    assert_eq!(first.clone().without_note().note, None);
}

#[test]
fn a_mark_outside_the_measured_time_is_not_measured_never_no_fault() {
    let d = tempfile::tempdir().unwrap();
    let dir = session(d.path(), &[(599, mark("m-late", 900, None))]);
    let r = &rows(&dir)[0];
    assert_eq!((r.outcome.as_str(), r.msg.code.as_str()), ("not_measured", "mk_not_measured"));
}

/// Hard case: two marks in the same second (a mark with `ago_s` and a later one) are two rows.
#[test]
fn two_marks_in_the_same_second_are_two_marks_and_a_repeated_line_is_one() {
    let d = tempfile::tempdir().unwrap();
    let dir = session(d.path(), &[(50, mark("m-1", 50, None)), (70, mark("m-2", 50, None)), (71, mark("m-2", 50, None))]);
    let ids: Vec<String> = marks(&dir).into_iter().map(|m| m.id).collect();
    assert_eq!(ids, ["m-1", "m-2"]);
    assert_eq!(rows(&dir).len(), 2);
}

/// Review 0428 r1 f2 (AGENTS rule 2): the running report builds the mark rows about once a minute.
/// For a fixed set of marks the lines read do not grow with the session length, and a mark whose
/// window has passed is not read again.
#[test]
fn a_rebuild_reads_no_more_lines_for_a_longer_session_and_no_samples_of_old_marks() {
    let extra = [(100, mark("m-a", 100, None)), (231, mark("m-b", 230, None))];
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let short = session(a.path(), &extra);
    let long = session_until(b.path(), &extra, 3_600);
    let build_twice = |dir: &Path| {
        let rep = crate::load(dir, &crate::LoadOpts::default()).unwrap().report;
        let mut cache = MarkCache::default();
        let first = cache.rows(dir, &rep);
        let first_read = cache.last_read();
        assert_eq!(cache.rows(dir, &rep), first, "the second build gives the same rows");
        (first, first_read, cache.last_read())
    };
    let (short_rows, short_1, short_2) = build_twice(&short);
    let (long_rows, long_1, long_2) = build_twice(&long);
    assert_eq!(long_rows, short_rows, "the same marks and facts");
    assert_eq!(long_rows, rows(&long), "the cache gives the rows of the one-shot build");
    assert_eq!(long_1.samples, short_1.samples, "the first build reads the sample windows of the marks only");
    assert_eq!((short_2.samples, long_2.samples), (0, 0), "a mark whose window has passed is not read again");
    assert!(long_2.events <= short_2.events, "the second build reads only the newest events day: {long_2:?} {short_2:?}");
}

/// Task 0219 r3 f1: a `vpn_down` or `ac_power_back` event near a mark is no canary fact (part a
/// records them only): the mark in the outage reads as with no alert. A driver reset there still
/// changes it, so the test sees the difference.
#[test]
fn a_vpn_or_power_alert_near_a_mark_does_not_change_its_outcome() {
    let outcome = |alert: Option<HostAlertKind>| {
        let d = tempfile::tempdir().unwrap();
        let mut extra = vec![(231, mark("m-b", 230, None))];
        extra.extend(alert.map(|a| (225, EventKind::host_alert(a, "d", None))));
        let dir = session(d.path(), &extra);
        rows(&dir).remove(0).outcome
    };
    let quiet = outcome(None);
    for kind in [HostAlertKind::VpnDown, HostAlertKind::AcPowerBack] {
        assert_eq!(outcome(Some(kind)), quiet, "{}", kind.as_str());
    }
    assert_ne!(outcome(Some(HostAlertKind::DriverReset)), quiet, "a host alert still counts");
}

/// Review 0428 r1 f6: `MarkRow.late` is left out of the JSON when false; the binding says so.
#[cfg(feature = "ts")]
#[test]
fn late_of_a_row_is_optional_in_the_binding_as_in_the_json() {
    use ts_rs::TS;
    let d = tempfile::tempdir().unwrap();
    let dir = session(d.path(), &[(100, mark("m-a", 100, None))]);
    let row = rows(&dir).remove(0);
    assert!(serde_json::to_value(&row).unwrap().get("late").is_none(), "the JSON has no `late` when false");
    let decl = MarkRow::decl(&ts_rs::Config::default());
    assert!(decl.contains("late?: boolean"), "{decl}");
}
