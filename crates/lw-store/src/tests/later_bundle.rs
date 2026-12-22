//! A mark bundle waits in the store for the end of its window (task 0607).

use super::sync_writer::SyncWriter;
use super::*;
use crate::evidence::{LiveNow, Trigger, add_later, finish_bundles, hold_for_test, read_index};
use crate::model::{EvidenceKind, EvidenceLive, EvidenceRead, EvidenceStatus};

/// A bundle takes some milliseconds; a slow host gets more.
pub(super) const PATIENCE: Duration = Duration::from_secs(30);

fn mark_at(at: DateTime<Utc>) -> Trigger {
    Trigger { kind: EvidenceKind::Mark, onset: at, end: at, paths: Vec::new(), network_caused: None, live: None }
}

fn no_live() -> LiveNow {
    Arc::new(|| EvidenceLive { verdict: None, canary: None, network_caused: None })
}

fn bundles(d: &Path) -> Vec<(DateTime<Utc>, EvidenceStatus)> {
    let EvidenceRead::Read(index) = read_index(&d.join("s")).unwrap() else { panic!("the index is readable") };
    index.entries.iter().map(|e| (e.onset, e.status)).collect()
}

/// The trigger leaves at the end of the window, with the live part of that moment.
#[test]
fn a_bundle_comes_at_the_end_of_its_window() {
    let at = t(2026, 3, 1, 12, 0, 0);
    let mut s = SyncWriter::new(at);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (asked2, clock) = (asked.clone(), s.clock.clone());
    let live: LiveNow = Arc::new(move || {
        asked2.lock().unwrap().push(clock.now());
        no_live()()
    });
    add_later(&s.later, mark_at(at), Receipt::stored(), live);
    s.periodic(at + chrono::Duration::seconds(59));
    assert!(asked.lock().unwrap().is_empty() && s.later.lock().unwrap().len() == 1, "the window is open");
    let end = at + chrono::Duration::seconds(60);
    s.periodic(end);
    assert_eq!(*asked.lock().unwrap(), [end], "while the session runs");
    s.periodic(end + chrono::Duration::seconds(1));
    s.close();
    assert_eq!(asked.lock().unwrap().len(), 1, "once");
    assert_eq!(bundles(s.d.path()), [(at, EvidenceStatus::Written)]);
}

/// The session ends with the windows of two marks open: both bundles are written. A mark that is
/// not in the event list has none.
#[tokio::test]
async fn the_close_writes_each_bundle_that_waits() {
    let d = tempfile::tempdir().unwrap();
    let at = t(2026, 3, 1, 12, 0, 0);
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), Live::new(), hooks(TestClock::at(at))).await.unwrap();
    let second = at + chrono::Duration::seconds(20);
    for onset in [at, second] {
        h.evidence_at_window_end(mark_at(onset), h.send_confirmed(note("mark")).unwrap(), no_live());
    }
    let (reply, lost) = crate::receipt::Reply::pair();
    drop(reply);
    h.evidence_at_window_end(mark_at(at + chrono::Duration::seconds(40)), lost, no_live());
    h.close(serde_json::json!({})).await.unwrap();
    assert_eq!(finish_bundles(d.path(), PATIENCE), 0);
    assert_eq!(bundles(d.path()), [(at, EvidenceStatus::Written), (second, EvidenceStatus::Written)]);
}

/// Review 0607 r1 M1 and S1: the job is slow. The close returns before it ends, and each trigger has
/// a `pending` entry of its own, also two marks of the same moment.
#[tokio::test]
async fn the_close_returns_before_a_slow_bundle_job_ends() {
    let d = tempfile::tempdir().unwrap();
    let at = t(2026, 3, 1, 12, 0, 0);
    // A close that waits for the job fails here: this wait is longer than PATIENCE.
    let hooks = Hooks { close_wait: 4 * PATIENCE, ..hooks(TestClock::at(at)) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), Live::new(), hooks).await.unwrap();
    let slow = hold_for_test(&d.path().join("s"));
    for _ in 0..2 {
        h.evidence_at_window_end(mark_at(at), h.send_confirmed(note("mark")).unwrap(), no_live());
    }
    tokio::time::timeout(PATIENCE, h.close(serde_json::json!({}))).await.expect("the close waits for the job").unwrap();
    assert_eq!(bundles(d.path()), [(at, EvidenceStatus::Pending); 2]);
    assert_eq!(finish_bundles(d.path(), Duration::ZERO), 2, "the service stops now: the number that is left");
    drop(slow);
    assert_eq!(finish_bundles(d.path(), PATIENCE), 0);
    assert_eq!(bundles(d.path()), [(at, EvidenceStatus::Written); 2]);
}

/// The same session opens again while its job runs: the recovery waits for the job, so each bundle
/// is written one time.
#[test]
fn a_session_that_opens_again_does_not_build_the_bundles_of_the_running_job() {
    let at = t(2026, 3, 1, 12, 0, 0);
    let s = SyncWriter::new(at);
    let slow = hold_for_test(&s.dir());
    for _ in 0..2 {
        add_later(&s.later, mark_at(at), Receipt::stored(), no_live());
    }
    let mut s = s.restart(at + chrono::Duration::seconds(5));
    s.periodic(at + chrono::Duration::seconds(6)); // starts the recovery
    assert_eq!(bundles(s.d.path()), [(at, EvidenceStatus::Pending); 2]);
    drop(slow);
    s.finish_bundles();
    s.close();
    let EvidenceRead::Read(index) = read_index(&s.dir()).unwrap() else { panic!("the index is readable") };
    assert_eq!(index.entries.iter().map(|e| e.written_at).collect::<Vec<_>>(), [Some(at); 2], "by the job of the first close");
}

/// Task 0610: a mark, a split and a kill before the build. The start opens a later session, and the
/// bundle of the closed one is written in the background: no step of the writer waits for it.
#[test]
fn a_later_session_writes_the_bundles_of_a_closed_one() {
    let at = t(2026, 3, 1, 12, 0, 0);
    let mut s = SyncWriter::new(at + chrono::Duration::minutes(5));
    let closed = s.d.path().join("20260301T115000Z");
    crate::evidence::add_pending_for_test(&closed, &mark_at(at));
    let status = || {
        let EvidenceRead::Read(index) = read_index(&closed).unwrap() else { panic!("the index is readable") };
        index.entries.iter().map(|e| e.status).collect::<Vec<_>>()
    };
    let other_build = crate::evidence::hold_turn_for_test();
    s.periodic(at + chrono::Duration::minutes(5));
    s.periodic(at + chrono::Duration::minutes(6));
    assert_eq!(status(), [EvidenceStatus::Pending], "the writer goes on");
    drop(other_build);
    s.finish_bundles();
    assert_eq!(status(), [EvidenceStatus::Written]);
    s.close();
}

/// The recovery of an open takes only the entries of the runs before. A mark that comes while it
/// waits keeps its live part.
#[test]
fn a_mark_during_the_recovery_keeps_its_live_part() {
    let at = t(2026, 3, 1, 12, 0, 0);
    let mut s = SyncWriter::new(at);
    let slow = hold_for_test(&s.dir());
    s.periodic(at); // starts the recovery, which waits
    add_later(&s.later, mark_at(at), Receipt::stored(), no_live());
    s.w.finish(None).unwrap();
    drop(slow);
    s.finish_bundles();
    let EvidenceRead::Read(index) = read_index(&s.dir()).unwrap() else { panic!("the index is readable") };
    let Some(EvidenceRead::Read(b)) = crate::evidence::read_bundle(&s.dir(), &index.entries[0].key).unwrap() else { panic!("a bundle") };
    assert!(b.live.is_some());
}
