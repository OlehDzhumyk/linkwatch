//! The bundle jobs of sessions that are closed (task 0607). The close does not wait for its job, so
//! the next session opens at once. The process keeps a list of these jobs: a second open of the same
//! session waits for its job before it looks at the `pending` entries, and the stop of the service
//! waits for all of them for a bounded time ([`finish_bundles`]).

use super::index;
use crate::model::EvidenceStatus;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

struct Jobs {
    running: Vec<(u64, PathBuf)>,
    count: u64,
}

static JOBS: Mutex<Jobs> = Mutex::new(Jobs { running: Vec::new(), count: 0 });
static ENDED: Condvar = Condvar::new();

fn jobs() -> MutexGuard<'static, Jobs> {
    JOBS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A job on the list. Its drop takes it off, also when the job panics or never starts.
pub(crate) struct Job(u64);

impl Job {
    /// Call it before the lock of the data dir is free, so each later open sees the job.
    pub(crate) fn start(session_dir: &Path) -> Self {
        let mut j = jobs();
        j.count += 1;
        let id = j.count;
        j.running.push((id, session_dir.to_path_buf()));
        Self(id)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        jobs().running.retain(|(id, _)| *id != self.0);
        ENDED.notify_all();
    }
}

/// A slow job of a closed session: its later bundle jobs wait until this one is dropped.
#[cfg(any(test, feature = "test-util"))]
pub fn hold_for_test(session_dir: &Path) -> impl Drop + Send + use<> {
    Job::start(session_dir)
}

/// The jobs of one session that run at one moment.
pub(crate) struct Earlier(Vec<u64>);

pub(crate) fn earlier(session_dir: &Path) -> Earlier {
    Earlier(jobs().running.iter().filter(|(_, d)| d == session_dir).map(|(id, _)| *id).collect())
}

impl Earlier {
    /// Waits until they ended: one session has one builder at a time. Only on a blocking thread.
    pub(crate) fn wait(&self) {
        let still = |j: &mut Jobs| j.running.iter().any(|(id, _)| self.0.contains(id));
        drop(ENDED.wait_while(jobs(), still).unwrap_or_else(|e| e.into_inner()));
    }
}

/// The service stops: waits at most `limit` for the bundle jobs of the closed sessions of
/// `data_dir`. Gives the number of bundles that are not written yet. Their entries are `pending` in
/// the index, and only an open of the same session writes them. Blocking.
pub fn finish_bundles(data_dir: &Path, limit: Duration) -> usize {
    let of_dir = |j: &Jobs| -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = j.running.iter().map(|(_, d)| d.clone()).filter(|d| d.parent() == Some(data_dir)).collect();
        dirs.sort();
        dirs.dedup();
        dirs
    };
    let end = Instant::now() + limit;
    let mut j = jobs();
    loop {
        let dirs = of_dir(&j);
        let rest = end.saturating_duration_since(Instant::now());
        if dirs.is_empty() || rest.is_zero() {
            drop(j);
            return dirs.iter().map(|d| pending(d)).sum();
        }
        j = ENDED.wait_timeout(j, rest).unwrap_or_else(|e| e.into_inner()).0;
    }
}

fn pending(session_dir: &Path) -> usize {
    let index = index::read(session_dir).unwrap_or_default();
    index.entries.iter().filter(|e| e.status == EvidenceStatus::Pending).count()
}
