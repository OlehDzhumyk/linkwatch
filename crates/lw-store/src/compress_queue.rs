//! The order of compressions: one at a time. A resumed long session has many plain day files,
//! and midnight closes one file per stream. All of them at once load a small measuring host,
//! and the report then blames that host.

use std::sync::Arc;
use tokio::runtime::Handle;
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;

/// Compressions that run at the same time. One keeps the other cores for the probes.
const AT_ONCE: usize = 1;

pub(crate) struct CompressQueue {
    rt: Handle,
    slot: Arc<Semaphore>,
}

impl CompressQueue {
    pub(crate) fn new(rt: Handle) -> Self {
        Self { rt, slot: Arc::new(Semaphore::new(AT_ONCE)) }
    }

    /// Runs `job` on a blocking thread when a slot is free. The handle ends after the job,
    /// or without running it when the queue stopped first.
    pub(crate) fn push(&self, job: impl FnOnce() + Send + 'static) -> JoinHandle<()> {
        let slot = self.slot.clone();
        self.rt.spawn(async move {
            let Ok(permit) = slot.acquire_owned().await else {
                return; // stopped: the file stays plain, the next open finds it
            };
            // The job owns the permit: the slot stays taken until the thread is done.
            let done = tokio::task::spawn_blocking(move || {
                job();
                drop(permit);
            });
            if let Err(e) = done.await {
                tracing::warn!(error = %e, "store: compression task failed");
            }
        })
    }

    /// No waiting job starts after this call. A job that runs now goes on.
    pub(crate) fn stop(&self) {
        self.slot.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    /// `close` gives up after a time limit and then releases the data dir lock: a job that
    /// still waits must not start after that.
    #[tokio::test]
    async fn stop_lets_the_running_job_finish_and_starts_no_other() {
        let queue = CompressQueue::new(Handle::current());
        let (started, mut starts) = mpsc::unbounded_channel();
        let (release, gate) = std::sync::mpsc::channel::<()>();
        let first_started = started.clone();
        let first = queue.push(move || {
            let _ = first_started.send(1);
            let _ = gate.recv();
        });
        let second = queue.push(move || {
            let _ = started.send(2);
        });
        assert_eq!(starts.recv().await, Some(1));

        queue.stop();
        release.send(()).unwrap();
        first.await.unwrap();
        second.await.unwrap();

        assert_eq!(starts.recv().await, None, "the waiting job ran after stop");
    }
}
