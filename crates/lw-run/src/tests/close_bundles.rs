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
    let _desk = crate::desk_lock::own_desk().await;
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
    assert_eq!(journal.iter().filter(|l| l.contains("bundles=2") && l.contains("the next start writes them")).count(), 1, "{journal:?}");
    assert_eq!(marks_of(&session), [EvidenceStatus::Pending; 2]);
    drop(slow);
    finish_bundles(d.path().to_path_buf(), PATIENCE).await;
    assert_eq!(marks_of(&session), [EvidenceStatus::Written; 2]);
    assert_eq!(lines.visible().len(), journal.len(), "no second warning");
}

/// Task 0610: no session opens after a switch, so the run ends. It waits for the bundle of the closed
/// session as a stop does; at the end of the wait, one warning has the number.
#[tokio::test]
async fn a_run_that_ends_because_no_session_opens_waits_for_the_bundles() {
    let _desk = crate::desk_lock::own_desk().await;
    for (wait, mark_ago_s) in [(Duration::ZERO, 40), (4 * PATIENCE, 10)] {
        let d = tempfile::tempdir().unwrap();
        let cfg = Arc::new(lo_config(d.path()));
        let mut p = Process::new(cfg.clone(), resolve_ifaces(&cfg), Live::new());
        p.bundle_wait = wait;
        let p = Arc::new(p);
        let (ctl, mut ctl_rx) = control::channel();
        let (_stop, mut stop_rx) = mpsc::channel(1);
        let (lines, _g) = crate::log::capture::capture();
        let pp = p.clone();
        let mut run = tokio::spawn(async move { session_loop(&pp, SessionRequest::default(), false, &mut stop_rx, &mut ctl_rx).await });
        let first = d.path().join(session_after(&p.live, None).await);
        mark(mark_ago_s).await;
        let slow = hold_for_test(&first);
        // A directory in the place of the lock file: no store opens, also for root.
        std::fs::remove_file(d.path().join(".lock")).unwrap();
        std::fs::create_dir(d.path().join(".lock")).unwrap();
        ctl.start_session(SessionRequest::default()).await.expect_err("the lock file is a directory");
        let left = usize::from(wait.is_zero());
        if left == 0 {
            // A slow host cannot make this fail: the run must still wait at the end of the time.
            tokio::time::timeout(Duration::from_millis(200), &mut run).await.expect_err("the run waits for the bundle");
            drop(slow);
        }
        tokio::time::timeout(PATIENCE, run).await.expect("the run ends").unwrap().unwrap_err();
        let want = [EvidenceStatus::Written, EvidenceStatus::Pending][left];
        assert_eq!(marks_of(&first), [want], "{wait:?}");
        let warned = lines.visible().iter().filter(|l| l.contains("bundles=1") && l.contains("the next start writes them")).count();
        assert_eq!(warned, left, "{wait:?}");
    }
}
