//! Task 0428: the marks of a stored session and what linkwatch saw at each (design §1.3), from
//! the real session loader and the real report.

use super::marks::{MarkRow, mark_rows, marks};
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
    let mut meta = synth::meta("m", t(0));
    meta.config = serde_json::json!({"intervals": {"probe_ms": 1000}});
    let mut s = SynthSession::create(data, &meta, t(0)).unwrap();
    s.write(t(0), vec![Record::Event(EventKind::Readiness { level: StartReadiness::Go })]);
    for second in 0..600 {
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
