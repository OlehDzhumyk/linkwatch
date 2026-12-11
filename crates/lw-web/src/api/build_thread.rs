//! The one thread for whole-session builds (task 0508, docs/adr/0020-one-build-thread.md).
//!
//! glibc gives each thread that allocates a malloc arena and keeps freed memory in it. When each
//! build ran on another thread of the blocking pool, the service kept about one analysis per such
//! thread (235 MB after 24 builds on a 5-day session, near `MemoryMax=256M`). All builds now run
//! on one long-lived thread, so they reuse one arena. The build permit (`api::build_permit`) still
//! lets one build run at a time; this thread only gives them the same place to run.

use std::panic::AssertUnwindSafe;
use std::sync::mpsc::{SendError, Sender};
use std::sync::{Mutex, PoisonError};

/// One build: a closure that sends its own result.
type Job = Box<dyn FnOnce() + Send>;

/// The queue of the build thread; `None` until the first build. The thread lives as long as the
/// process: it is not joined at shutdown, and a build that runs then ends with the process (a
/// build only reads session files).
static QUEUE: Mutex<Option<Sender<Job>>> = Mutex::new(None);

/// Runs `f` on the build thread. The receiver gets the result; it gets an error when `f` panics
/// (the thread catches the panic and takes the next build) or when no thread could start. A caller
/// that drops the receiver does not stop `f`: what `f` holds (the build permit) stays until it ends.
pub(super) fn run<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> tokio::sync::oneshot::Receiver<T> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    submit(Box::new(move || {
        let _ = tx.send(f());
    }));
    rx
}

fn submit(job: Job) {
    let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
    let job = match queue.as_ref() {
        Some(q) => match q.send(job) {
            Ok(()) => return,
            Err(SendError(job)) => job,
        },
        None => job,
    };
    // First build, or the thread is gone (it catches panics, so only an abort of the thread).
    match start() {
        Ok(q) => {
            let _ = q.send(job);
            *queue = Some(q);
        }
        // The job drops here: its receiver gets an error and the API answers 500.
        Err(e) => tracing::error!("cannot start the web build thread: {e}"),
    }
}

fn start() -> std::io::Result<Sender<Job>> {
    let (tx, rx) = std::sync::mpsc::channel::<Job>();
    std::thread::Builder::new().name("lw-web-build".into()).spawn(move || {
        for job in rx {
            if std::panic::catch_unwind(AssertUnwindSafe(job)).is_err() {
                tracing::error!("a web build panicked; the build thread takes the next one");
            }
        }
    })?;
    Ok(tx)
}
