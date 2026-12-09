//! Task 0326 round 2b hard cases of the window rebuild (ADR 0013 D5): a day change during a
//! rebuild, two requests while it runs, a build that fails.

use super::windowed::{Job, Submit, WindowedSession};
use crate::analyze::Report;
use crate::model::*;
use crate::store::synth::{self, SynthSession};
use chrono::{DateTime, Duration, TimeZone, Utc};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

/// 2026-03 `day` at `h`:`m` UTC.
fn utc(day: u32, h: u32, m: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, day, h, m, 0).unwrap()
}

/// Day 8 at noon: a window of 7 days from day 2.
fn day8() -> DateTime<Utc> {
    utc(8, 12, 0)
}

fn sample() -> Record {
    let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let s = serde_json::json!({
        "iface": "eth0", "role": IfaceRole::Ethernet, "link": link, "net": {"ok": 3, "of": 3}, "gw": {"ok": true},
        "rx_delta": 0, "tx_delta": 0, "speedtest_active": false, "state": PathState::Ok,
    });
    Record::Sample(serde_json::from_value(s).unwrap())
}

/// 20 minutes over midnight: day 1 (2026-03-01) and day 2.
fn session(data: &Path) -> PathBuf {
    let start = utc(1, 23, 50);
    let mut s = SynthSession::create(data, &synth::meta("s", start), start).unwrap();
    (0..1200).for_each(|i| s.write(start + Duration::seconds(i), vec![sample()]));
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    dir
}

/// A serial queue on one thread, as the heavy queue of the process.
fn queue() -> (Submit, mpsc::Sender<Job>) {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::spawn(move || rx.into_iter().for_each(|job| job()));
    let q = tx.clone();
    (Arc::new(move |job| q.send(job).is_ok()), tx)
}

/// Holds the queue until the returned sender is dropped.
fn block(q: &mpsc::Sender<Job>) -> mpsc::Sender<()> {
    let (tx, rx) = mpsc::channel::<()>();
    q.send(Box::new(move || {
        let _ = rx.recv();
    }))
    .unwrap();
    tx
}

/// Waits until every job before this call ran.
fn drain(q: &mpsc::Sender<Job>) {
    let (tx, rx) = mpsc::channel();
    q.send(Box::new(move || {
        let _ = tx.send(());
    }))
    .unwrap();
    rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
}

fn rebuilding(r: &Report) -> bool {
    r.findings_msg.iter().any(|m| m.code == "f_report_rebuilding")
}

#[test]
fn a_day_change_serves_the_old_report_marked_until_one_new_window_is_built() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path());
    let (submit, q) = queue();
    let mut w = WindowedSession::new(&dir, 7, submit);
    // The first request has no old report: it waits for the build of the window.
    let first = w.report_at(utc(2, 0, 30)).unwrap();
    assert_eq!(first.kept_from, None, "the window starts before the session");
    assert!(!rebuilding(&first));
    // The day changes while the queue is busy: two requests get the old report, marked old.
    let gate = block(&q);
    for request in 0..2 {
        let r = w.report_at(day8()).unwrap();
        assert!(rebuilding(&r), "request {request}");
        assert_eq!(r.kept_from, None, "request {request}: never a half-built report");
        assert_eq!(r.from, first.from, "request {request}: the old window");
    }
    drop(gate);
    drain(&q);
    let new = w.report_at(day8()).unwrap();
    assert!(!rebuilding(&new));
    assert_eq!(new.kept_from, Some(utc(2, 0, 0)), "the new window starts at day 2");
    // Only one build ran for the two requests: nothing is left on the queue to give a new window.
    assert_eq!(w.report_at(day8()).unwrap().kept_from, Some(utc(2, 0, 0)));
}

#[test]
fn a_failed_build_serves_the_old_report_and_the_next_request_tries_again() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path());
    let (submit, q) = queue();
    let mut w = WindowedSession::new(&dir, 7, submit);
    w.report_at(utc(2, 0, 30)).unwrap();
    // The folder is gone while the window moves: the build fails.
    let away = data.path().join("away");
    std::fs::rename(&dir, &away).unwrap();
    let gate = block(&q);
    assert!(rebuilding(&w.report_at(day8()).unwrap()));
    drop(gate);
    drain(&q);
    let failed = w.report_at(day8()).unwrap();
    assert!(!rebuilding(&failed), "no build runs now: the report does not say one does");
    assert!(failed.findings_msg.iter().any(|m| m.code == "f_report_build_failed"), "the failure serves the old report, marked");
    // The folder is back: the next request builds the window again.
    std::fs::rename(&away, &dir).unwrap();
    let _ = w.report_at(day8()).unwrap();
    drain(&q);
    let again = w.report_at(day8()).unwrap();
    assert!(!rebuilding(&again));
    assert_eq!(again.kept_from, Some(utc(2, 0, 0)));
}

#[test]
fn a_failed_first_build_is_an_error_not_an_empty_report() {
    let data = tempfile::tempdir().unwrap();
    let (submit, _q) = queue();
    let mut w = WindowedSession::new(&data.path().join("missing"), 7, submit);
    assert!(w.report_at(day8()).is_err());
}

#[test]
fn with_the_queue_gone_the_window_is_built_in_the_request() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path());
    let mut w = WindowedSession::new(&dir, 7, Arc::new(|_| false));
    assert_eq!(w.report_at(day8()).unwrap().kept_from, Some(utc(2, 0, 0)));
}

/// Review r1 f10: a session shorter than the window keeps its analyzer over a day change (the
/// first day read does not move): no rebuild, no old-report mark, nothing cut.
#[test]
fn a_day_change_inside_a_short_session_rebuilds_nothing() {
    let data = tempfile::tempdir().unwrap();
    let dir = session(data.path());
    let (submit, q) = queue();
    let mut w = WindowedSession::new(&dir, 7, submit);
    w.report_at(utc(2, 0, 30)).unwrap();
    let _gate = block(&q);
    // The queue is held: a rebuild would serve the old report, marked.
    let r = w.report_at(utc(5, 12, 0)).unwrap();
    assert!(!rebuilding(&r) && r.kept_from.is_none(), "{:?}", r.findings_msg);
}
