//! The one serial queue for heavy work of the process (ADR 0013 D5 rule 8): the window rebuild of
//! the live analysis (web report), the age job of the retention pass in `stable` (store) and, from
//! round 2c, the daily summaries. One dedicated thread runs one job at a time, so two analyzers
//! never exist at the same time (one memory peak), and the tick loop never waits for a job: it
//! runs on its own tokio tasks, and a job never takes a lock of the tick loop.
//!
//! [`shared`] is the one queue of the process. The store of each session gets it
//! (`StoreHandle::set_heavy_queue`), and [`run_with`](crate::run_with) gives it with the window
//! setting to the web report through [`install`] (the surface reads [`installed`]; the seam
//! `Frontend` is not changed for it).
//!
//! Priority: ADR 0013 D5 rule 8 asks for nice 10 (`setpriority` on the thread id). The workspace
//! forbids `unsafe`, and no safe wrapper of `setpriority` is a dependency yet, so the thread runs
//! at normal priority; the run-loop test (`tests/heavy_queue.rs`) proves that a rebuild makes no
//! host-late tick.

use std::sync::{Arc, Mutex, OnceLock, mpsc};

/// One job of the queue.
pub type Job = Box<dyn FnOnce() + Send>;

/// A handle of the queue. Cloning gives another handle of the same queue.
#[derive(Clone)]
pub struct HeavyQueue {
    tx: mpsc::Sender<Job>,
}

impl HeavyQueue {
    /// Starts the thread of the queue. It ends when the last handle is dropped.
    pub fn start() -> std::io::Result<Self> {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new().name("lw-heavy".into()).spawn(move || {
            for job in rx {
                // A panic of one job must not end the queue: the next job runs.
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).is_err() {
                    tracing::error!("heavy queue: a job panicked");
                }
            }
        })?;
        Ok(Self { tx })
    }

    /// Puts `job` at the end of the queue; `false` when the thread is gone.
    pub fn submit(&self, job: Job) -> bool {
        self.tx.send(job).is_ok()
    }

    /// The queue as the function that the store and the session service take.
    pub fn submitter(&self) -> Arc<dyn Fn(Job) -> bool + Send + Sync> {
        let q = self.clone();
        Arc::new(move |job| q.submit(job))
    }
}

/// What the live analysis of the running session gets from the process.
#[derive(Clone)]
pub struct Analysis {
    pub queue: HeavyQueue,
    /// The retention setting: the window exists only when retention is on.
    pub retention: lw_model::Retention,
    /// `MemTotal` of the host in bytes, `None` when it cannot be read. The surface turns both
    /// into the days of the window (`lw_session::window::window_days`, the one place of the rule).
    pub mem_total: Option<u64>,
}

/// The one queue of the process: started at the first call, never replaced. Every run, the store
/// of every session and the web report put their jobs on it, so parallel runs in one test binary
/// share one serial queue, as the process does.
static QUEUE: OnceLock<HeavyQueue> = OnceLock::new();

/// The queue of this process; starts its thread at the first call.
pub fn shared() -> std::io::Result<HeavyQueue> {
    if let Some(q) = QUEUE.get() {
        return Ok(q.clone());
    }
    let q = HeavyQueue::start()?;
    // Two first calls at once: the second queue is dropped and its thread ends.
    Ok(QUEUE.get_or_init(|| q).clone())
}

/// The window setting of the web report: the retention and `MemTotal` of the run. Only the web
/// surface reads it (through [`installed`]); a run writes it at start, the last run wins.
static INSTALLED: Mutex<Option<Analysis>> = Mutex::new(None);

/// Makes `a` the analysis setting of this process (the last call wins).
pub fn install(a: Analysis) {
    *INSTALLED.lock().unwrap_or_else(|e| e.into_inner()) = Some(a);
}

/// The analysis setting of this process; `None` when no run installed one (tests, the CLI).
pub fn installed() -> Option<Analysis> {
    INSTALLED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_run_one_at_a_time_in_order_and_a_panic_does_not_end_the_queue() {
        let q = HeavyQueue::start().unwrap();
        let (tx, rx) = mpsc::channel();
        let running = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        for i in 0..4 {
            let (tx, running) = (tx.clone(), running.clone());
            assert!(q.submit(Box::new(move || {
                let at_once = running.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                // Some work, so that a second thread would overlap it.
                std::hint::black_box((0..200_000u64).sum::<u64>());
                running.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                if i == 1 {
                    panic!("job 1 fails");
                }
                tx.send((i, at_once)).unwrap();
            })));
        }
        let got: Vec<(i32, usize)> = (0..3).map(|_| rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap()).collect();
        assert_eq!(got, vec![(0, 1), (2, 1), (3, 1)]);
    }
}

#[cfg(test)]
#[path = "tests/heavy_queue.rs"]
mod run_loop_tests;
