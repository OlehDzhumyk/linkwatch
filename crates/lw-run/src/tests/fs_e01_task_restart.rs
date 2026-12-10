//! docs/FAILURE-SCENARIOS.md E1: a task panics. The supervisor records a `task_restart` event for
//! each failure, starts the task again after a backoff, and the other tasks go on.

use super::*;
use crate::fs_network_facts::{ctx_on, events_so_far};
use std::sync::atomic::AtomicUsize;

/// Longest wait for the two restarts: the backoff is 1 s, then 2 s.
const PATIENCE: Duration = Duration::from_secs(30);

/// The first backoff is 1 s, the second 2 s; a little less, as timers may fire early by a few
/// milliseconds.
const FIRST_GAP_MIN: Duration = Duration::from_millis(900);
const SECOND_GAP_MIN: Duration = Duration::from_millis(1900);

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fs_e01_a_task_that_panics_twice_is_restarted_twice_and_runs_again() {
    let d = tempfile::tempdir().unwrap();
    let (ctx, stop) = ctx_on(d.path(), &["lo"], Default::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    let runs = Arc::new(AtomicUsize::new(0));
    let starts = Arc::new(Mutex::new(Vec::new()));
    let (running_tx, mut running) = mpsc::unbounded_channel();
    let task = {
        let (runs, starts) = (runs.clone(), starts.clone());
        move |c: Ctx| {
            // Lower bounds only (task 0465): a busy host makes the gaps longer, never shorter.
            starts.lock().unwrap().push(std::time::Instant::now()); // ak-allow(test-wall-clock): lower bounds only until 2027-03-09
            let (n, running_tx) = (runs.fetch_add(1, Ordering::SeqCst), running_tx.clone());
            async move {
                match n {
                    0 => panic!("boom one"),
                    1 => panic!("boom two"),
                    _ => {
                        running_tx.send(n).unwrap();
                        let _ = c.shutdown.clone().wait_for(|stop| *stop).await;
                        Ok(())
                    }
                }
            }
        }
    };
    let supervisor = tokio::spawn(supervise("probe", ctx.clone(), task));

    // The third start proves the restart: no stop was sent before it.
    let third = tokio::time::timeout(PATIENCE, running.recv()).await.expect("the task was not started again").unwrap();
    assert_eq!(third, 2, "the task runs a third time");
    stop.send(true).unwrap();
    tokio::time::timeout(PATIENCE, supervisor).await.expect("the supervisor did not stop").unwrap();

    let restarts: Vec<(String, String)> = events_so_far(&ctx, &mut feed)
        .await
        .into_iter()
        .filter_map(|ev| match ev {
            EventKind::TaskRestart { task, error } => Some((task, error)),
            _ => None,
        })
        .collect();
    let want = [("probe".to_string(), "panic: boom one".to_string()), ("probe".to_string(), "panic: boom two".to_string())];
    assert_eq!(restarts, want, "one task_restart event for each panic, none for the stop");

    // The backoff is bounded and doubles: 1 s, then 2 s. Lower bounds only: a slow host makes
    // the gaps longer, never shorter.
    let starts = starts.lock().unwrap().clone();
    let gaps: Vec<Duration> = starts.windows(2).map(|w| w[1] - w[0]).collect();
    assert_eq!(gaps.len(), 2, "three starts: {starts:?}");
    assert!(gaps[0] >= FIRST_GAP_MIN, "the first backoff is 1 s: {gaps:?}");
    assert!(gaps[1] >= gaps[0], "the second backoff is not shorter than the first: {gaps:?}");
    assert!(gaps[1] >= SECOND_GAP_MIN, "the second backoff doubles to 2 s: {gaps:?}");
}
