//! A mark bundle waits in the store for the end of its window (task 0607).

use super::*;
use crate::evidence::{LiveNow, Trigger, read_index};
use crate::model::{EvidenceKind, EvidenceLive, EvidenceRead, EvidenceStatus};

/// Longest wait for the periodic work (once a second) and its job.
const PATIENCE: Duration = Duration::from_secs(30);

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

#[tokio::test]
async fn a_bundle_comes_at_the_end_of_its_window() {
    let d = tempfile::tempdir().unwrap();
    let at = t(2026, 3, 1, 12, 0, 0);
    let clock = TestClock::at(at);
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), Live::new(), hooks(clock.clone())).await.unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (asked2, clock2) = (asked.clone(), clock.clone());
    let live: LiveNow = Arc::new(move || {
        asked2.lock().unwrap().push(clock2.now());
        no_live()()
    });
    h.evidence_at_window_end(mark_at(at), h.send_confirmed(note("the mark")).unwrap(), live);
    clock.set(at + chrono::Duration::seconds(59));
    tokio::time::sleep(Duration::from_millis(2500)).await; // two rounds of the periodic work
    assert!(bundles(d.path()).is_empty() && asked.lock().unwrap().is_empty(), "the window is open");
    let end = at + chrono::Duration::seconds(60);
    clock.set(end);
    let written = async {
        while bundles(d.path()) != [(at, EvidenceStatus::Written)] {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(PATIENCE, written).await.expect("the bundle is written while the session runs");
    assert_eq!(*asked.lock().unwrap(), [end], "the live part is of the end of the window");
    h.close(serde_json::json!({})).await.unwrap();
    assert_eq!(bundles(d.path()).len(), 1, "the close writes it no second time");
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
    assert_eq!(bundles(d.path()), [(at, EvidenceStatus::Written), (second, EvidenceStatus::Written)]);
}
