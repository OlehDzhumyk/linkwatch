//! Task 0607: a mark a moment before the end of its session, and the bundle job of that session. A
//! switch does not wait for the job; the stop of the service waits for it for a bounded time.

use super::b3_readiness_open::{PATIENCE, lo_config, poll_for, session_after};
use super::*;
use crate::mark_intake::{desk, web_request};
use crate::model::{EvidenceKind, EvidenceRead, EvidenceStatus, MarkSource};
use std::path::Path;
use store::evidence::{hold_for_test, read_index};

fn marks_of(dir: &Path) -> Vec<EvidenceStatus> {
    let EvidenceRead::Read(index) = read_index(dir).unwrap() else { panic!("the index is readable") };
    index.entries.iter().filter(|e| e.kind == EvidenceKind::Mark).map(|e| e.status).collect()
}

/// A mark as the web makes it `ago_s` before now, when the mark task of the session runs. Two marks
/// need 10 s between them (the gap rule).
async fn mark(ago_s: i64) {
    let at = chrono::Utc::now() - chrono::TimeDelta::seconds(ago_s);
    poll_for("no mark was made", || desk().accept(&web_request(None, 0, at), MarkSource::Web, at).ok()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_switch_does_not_wait_for_a_bundle_and_the_stop_does() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    let (ctl, ctl_rx) = control::channel();
    let (stop, stop_rx) = mpsc::channel(1);
    let run = tokio::spawn(run_with(lo_config(d.path()), RunOpts::default(), live.clone(), (ctl.clone(), ctl_rx), stop_rx, None));
    let first = d.path().join(session_after(&live, None).await);
    mark(30).await; // its window is open for 30 s more, so only the close makes the bundle
    let slow = hold_for_test(&first);
    let desk = SessionRequest { point: Some("Desk".into()), ..Default::default() };
    let second = tokio::time::timeout(PATIENCE, ctl.start_session(desk)).await.expect("the switch waits for the bundle").unwrap();
    assert_eq!(marks_of(&first), [EvidenceStatus::Pending], "its entry is there, and the next session runs");
    drop(slow);
    mark(0).await;
    stop.send("test").await.unwrap();
    run.await.unwrap().unwrap();
    for dir in [first, d.path().join(second)] {
        assert_eq!(marks_of(&dir), [EvidenceStatus::Written], "at the end of the run");
    }
}

/// The limit of the stop is over: one warning has the number, and the entries are in the index.
#[tokio::test]
async fn a_stop_before_the_bundles_are_written_says_how_many_are_left() {
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(d.path(), &[], Config::default()).await;
    let session = d.path().join("facts");
    let slow = hold_for_test(&session);
    let at = chrono::Utc::now();
    for _ in 0..2 {
        let trigger =
            store::evidence::Trigger { kind: EvidenceKind::Mark, onset: at, end: at, paths: Vec::new(), network_caused: None, live: None };
        ctx.store.evidence(trigger);
    }
    (*ctx.store).clone().close(serde_json::json!({})).await.unwrap();
    let (lines, _g) = crate::log::capture::capture();
    finish_bundles(d.path().to_path_buf(), Duration::ZERO).await;
    let journal = lines.visible();
    assert_eq!(
        journal.iter().filter(|l| l.contains("bundles=2") && l.contains("those of an earlier session stay pending")).count(),
        1,
        "{journal:?}"
    );
    assert_eq!(marks_of(&session), [EvidenceStatus::Pending; 2]);
    drop(slow);
    finish_bundles(d.path().to_path_buf(), PATIENCE).await;
    assert_eq!(marks_of(&session), [EvidenceStatus::Written; 2]);
    assert_eq!(lines.visible().len(), journal.len(), "no second warning");
}
