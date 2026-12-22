//! The recovery of closed sessions (task 0610). A split or a switch closes a session, and a start
//! continues only the newest one, so no open comes for the `pending` entries that a stop, a crash or a
//! failed build left there. The store of the open session looks for them in the background. State
//! table: docs/design/canary-mark-and-stats.md §1.4.

use super::jobs::{Job, Order};
use super::limits::{CLOSED_SESSIONS_PER_PASS, EXPIRE_EVERY};
use super::{head, left};
use crate::model::EvidenceStatus;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Instant;

/// The passes over the sessions of the data dir, for as long as one session is open.
#[derive(Default)]
pub(crate) struct Walk {
    /// The next pass starts at this session, counted from the newest.
    next: usize,
    /// The pass that runs; it gives the start of the next one.
    running: Option<mpsc::Receiver<usize>>,
    last: Option<Instant>,
}

impl Walk {
    /// Starts a pass on a blocking task of its own when one is due and none runs.
    pub(crate) fn tick(&mut self, data_dir: &Path, clock: &Arc<dyn crate::Clock>, rt: &tokio::runtime::Handle, disk_mode: bool) {
        if let Some(rx) = &self.running {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                Ok(next) => self.next = next,
                // A panic: the older sessions still get their pass.
                Err(mpsc::TryRecvError::Disconnected) => self.next += CLOSED_SESSIONS_PER_PASS,
            }
            self.running = None;
        }
        if self.last.is_some_and(|t| t.elapsed() < EXPIRE_EVERY) {
            return;
        }
        self.last = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        self.running = Some(rx);
        // On the list from now on: a stop also waits while the pass looks for its sessions.
        let (scan, first) = (Job::start(data_dir), self.next);
        let (data_dir, clock) = (data_dir.to_path_buf(), clock.clone());
        rt.spawn_blocking(move || {
            let _ = tx.send(pass(&data_dir, first, scan, clock.as_ref(), disk_mode));
        });
    }
}

/// A closed session with `pending` entries, and its job.
struct Found {
    dir: PathBuf,
    /// The entries of the moment when the job started: a later open of the session adds its own.
    keys: Vec<String>,
    job: Job,
}

impl Found {
    fn at(dir: PathBuf) -> Option<Self> {
        let job = Job::start_if_idle(&dir)?;
        let keys = left::pending_keys(&dir);
        (!keys.is_empty()).then_some(Self { dir, keys, job })
    }
}

/// Reads the index of at most [`CLOSED_SESSIONS_PER_PASS`] sessions from the session `first` on, and
/// ends their `pending` entries. All jobs are on the list before the first build, so a stop counts
/// each bundle that is left. Gives the start of the next pass.
fn pass(data_dir: &Path, first: usize, scan: Job, clock: &dyn crate::Clock, disk_mode: bool) -> usize {
    let sessions = newest_first(data_dir);
    let end = first + CLOSED_SESSIONS_PER_PASS;
    let next = if sessions.len() > end { end } else { 0 };
    let found: Vec<Found> = sessions.into_iter().skip(first).take(CLOSED_SESSIONS_PER_PASS).filter_map(Found::at).collect();
    drop(scan);
    for Found { dir, keys, job } in found {
        let ended = recover(&dir, &keys, clock, disk_mode);
        // A person can delete an old session at any time: nothing is left to write.
        if let Err(e) = ended.or_else(|e| if dir.is_dir() { Err(e) } else { Ok(()) }) {
            tracing::warn!(session = %crate::session_id::journal_dir(&dir), error = %e, "evidence: the bundles of a closed session were not written; the next pass tries again");
        }
        drop(job);
    }
    next
}

/// Ends the entries `keys` of one closed session.
fn recover(dir: &Path, keys: &[String], clock: &dyn crate::Clock, disk_mode: bool) -> io::Result<()> {
    let idx = left::recover(dir, keys, clock.now(), disk_mode, Order::Last)?;
    // The build removes the head file of its bundle; the other entries ended without a build.
    for e in idx.entries.iter().filter(|e| e.status != EvidenceStatus::Pending && keys.contains(&e.key)) {
        head::remove(dir, &e.key);
    }
    Ok(())
}

/// The session dirs of the data dir. A name starts with the time of the start, so the order needs
/// no file of a session; a dir with another name comes last. A link is no session of this data dir.
fn newest_first(data_dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(data_dir) else { return Vec::new() };
    let dirs = rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    let mut names: Vec<String> = dirs.filter_map(|e| e.file_name().into_string().ok()).filter(|n| !n.starts_with('.')).collect();
    names.sort_by_cached_key(|n| std::cmp::Reverse((crate::session_id::is_session_name(n), n.clone())));
    names.into_iter().map(|n| data_dir.join(n)).collect()
}

#[cfg(test)]
#[path = "closed_tests.rs"]
mod tests;
