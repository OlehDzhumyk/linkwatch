//! The bundle jobs of the process (tasks 0607, 0610). The close of a session does not wait for its
//! job, so the next session opens at once. The process keeps a list of these jobs: a second open of
//! the same session waits for its job before it looks at the `pending` entries, the recovery of closed
//! sessions ([`super::closed`]) leaves a session with a job alone, and the stop of the service waits
//! for all of them for a bounded time ([`finish_bundles`]). All builds of the process take turns.

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

struct Jobs {
    /// The session dir of each job; the data dir for a scan of the recovery.
    running: Vec<(u64, PathBuf)>,
    /// The session dirs that a store of this process has open.
    open: Vec<(u64, PathBuf)>,
    count: u64,
    /// A builder has the turn.
    building: bool,
    /// The builders of [`Order::First`] that wait for the turn.
    first: usize,
}

static JOBS: Mutex<Jobs> = Mutex::new(Jobs { running: Vec::new(), open: Vec::new(), count: 0, building: false, first: 0 });
static CHANGED: Condvar = Condvar::new();

fn jobs() -> MutexGuard<'static, Jobs> {
    JOBS.lock().unwrap_or_else(|e| e.into_inner())
}

fn wait_while(j: MutexGuard<'static, Jobs>, busy: impl FnMut(&mut Jobs) -> bool) -> MutexGuard<'static, Jobs> {
    CHANGED.wait_while(j, busy).unwrap_or_else(|e| e.into_inner())
}

impl Jobs {
    fn next_id(&mut self) -> u64 {
        self.count += 1;
        self.count
    }

    fn start(&mut self, dir: &Path) -> Job {
        let id = self.next_id();
        self.running.push((id, dir.to_path_buf()));
        Job(id)
    }

    /// A builder of `order` can take the turn now.
    fn is_free_for(&self, order: Order) -> bool {
        !self.building && (order == Order::First || self.first == 0)
    }
}

/// A job on the list. Its drop takes it off, also when the job panics or never starts.
pub(crate) struct Job(u64);

impl Job {
    /// Call it before the lock of the data dir is free, so each later open sees the job.
    pub(crate) fn start(session_dir: &Path) -> Self {
        jobs().start(session_dir)
    }

    /// A job of the recovery; `None` when the session is open or has a job.
    pub(crate) fn start_if_idle(session_dir: &Path) -> Option<Self> {
        let mut j = jobs();
        let busy = j.running.iter().chain(&j.open).any(|(_, d)| d == session_dir);
        (!busy).then(|| j.start(session_dir))
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        jobs().running.retain(|(id, _)| *id != self.0);
        CHANGED.notify_all();
    }
}

/// A slow job of a closed session: its later bundle jobs wait until this one is dropped.
#[cfg(any(test, feature = "test-util"))]
pub fn hold_for_test(session_dir: &Path) -> impl Drop + Send + use<> {
    Job::start(session_dir)
}

/// A session that a store has open: the recovery leaves it alone until the drop.
pub(crate) struct OpenSession(u64);

impl OpenSession {
    pub(crate) fn new(session_dir: &Path) -> Self {
        let mut j = jobs();
        let id = j.next_id();
        j.open.push((id, session_dir.to_path_buf()));
        Self(id)
    }
}

impl Drop for OpenSession {
    fn drop(&mut self) {
        jobs().open.retain(|(id, _)| *id != self.0);
    }
}

/// Who builds before whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// The open session, and the close of a session: a stop gives them a bounded time.
    First,
    /// The recovery of closed sessions.
    Last,
}

/// The turn to build, until the drop: the process builds one bundle at a time, because a build holds
/// the lines of its window in memory and a small host measures at the same time.
pub(crate) struct Turn(());

/// Waits for the turn. Only on a blocking thread, and not by a thread that has the turn.
pub(crate) fn turn(order: Order) -> Turn {
    let mut j = jobs();
    let first = usize::from(order == Order::First);
    j.first += first;
    let mut j = wait_while(j, |j| !j.is_free_for(order));
    j.first -= first;
    j.building = true;
    Turn(())
}

impl Drop for Turn {
    fn drop(&mut self) {
        jobs().building = false;
        CHANGED.notify_all();
    }
}

/// The session has a job that runs or waits.
pub(crate) fn has_job(session_dir: &Path) -> bool {
    jobs().running.iter().any(|(_, d)| d == session_dir)
}

/// The jobs of one session that run at one moment.
pub(crate) struct Earlier(Vec<u64>);

pub(crate) fn earlier(session_dir: &Path) -> Earlier {
    Earlier(jobs().running.iter().filter(|(_, d)| d == session_dir).map(|(id, _)| *id).collect())
}

impl Earlier {
    /// Waits until they ended: one session has one builder at a time. Only on a blocking thread.
    pub(crate) fn wait(&self) {
        drop(wait_while(jobs(), |j| j.running.iter().any(|(id, _)| self.0.contains(id))));
    }
}

/// The service stops: waits at most `limit` for the bundle jobs of the closed sessions of
/// `data_dir`, also those of the recovery. Gives the number of bundles that are not written yet.
/// Their entries are `pending` in the index, and the next start writes them. Blocking.
pub fn finish_bundles(data_dir: &Path, limit: Duration) -> usize {
    let of_dir = |j: &Jobs| -> Vec<PathBuf> {
        let ours = |d: &PathBuf| d == data_dir || d.parent() == Some(data_dir);
        let mut dirs: Vec<PathBuf> = j.running.iter().map(|(_, d)| d.clone()).filter(ours).collect();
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
        j = CHANGED.wait_timeout(j, rest).unwrap_or_else(|e| e.into_inner()).0;
    }
}

fn pending(session_dir: &Path) -> usize {
    super::left::pending_keys(session_dir).len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bundles of the open session go before those of the recovery, whoever asked first.
    #[test]
    fn the_open_session_builds_before_the_recovery() {
        let free = |building, first| {
            let j = Jobs { running: Vec::new(), open: Vec::new(), count: 0, building, first };
            [Order::First, Order::Last].map(|o| j.is_free_for(o))
        };
        assert_eq!(free(false, 0), [true, true]);
        assert_eq!(free(false, 1), [true, false], "a builder of the open session waits");
        assert_eq!([free(true, 0), free(true, 1)], [[false, false]; 2], "one build at a time");
    }
}
