//! The incident evidence bundle (ADR 0018): a redacted copy of the stored lines around an incident.
//!
//! The run sends one [`Trigger`] ([`crate::StoreHandle::evidence`]); it waits in a queue that the
//! retention pass reads as protected (D4 rule 2) until the store has added its `pending` index
//! entry. The [`Driver`] runs on the writer's maintenance step and does the file work on a
//! blocking task of its own: never in the tick loop or a writer step. lw-store calls no lw-core
//! rule: `network_caused` and the live mark come in the trigger.

mod collect;
mod cut;
mod files;
mod head;
pub(crate) mod index;
mod later;
mod limits;
mod redact;
mod report;
mod write;

pub use files::{is_read, mark_read, read_bundle, read_index, valid_key};
pub use later::LiveNow;
pub(crate) use later::Waiting;
#[cfg(test)]
pub(crate) use later::add as add_later;
pub use limits::{BUNDLE_MIN_OUTAGE_S, MARK_BUNDLES_PER_DAY};
pub use report::{ReportFill, entries, head_onsets, late_days, set_report_parts};

use crate::model::{EvidenceKind, EvidenceLive, NotWrittenReason};
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use index::Outcome;
use limits::{AFTER_END_S, BEFORE_ONSET_S, DIR_MODE, EXPIRE_EVERY, HEAD_AT};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

/// `<session>/evidence`, and its `read/` marks (ADR 0018 D1).
pub const EVIDENCE_DIR: &str = "evidence";
pub const READ_DIR: &str = "read";

/// One trigger from the run (ADR 0018 D2 rule 1): `(kind, onset, end, paths, network_caused)`, and
/// the live verdict and health mark at the end for the `live` section.
#[derive(Debug, Clone, PartialEq)]
pub struct Trigger {
    pub kind: EvidenceKind,
    pub onset: DateTime<Utc>,
    pub end: DateTime<Utc>,
    /// The interfaces with a bad state in the outage; empty for a mark.
    pub paths: Vec<String>,
    pub network_caused: Option<bool>,
    pub live: Option<EvidenceLive>,
}

impl Trigger {
    /// The window (ADR 0018 D2): onset - 120 s to end + 60 s; a mark: its time - 120 s to + 60 s.
    pub fn window(&self) -> (DateTime<Utc>, DateTime<Utc>) {
        let end = if self.kind == EvidenceKind::Mark { self.onset } else { self.end };
        (self.onset - TimeDelta::seconds(BEFORE_ONSET_S), end + TimeDelta::seconds(AFTER_END_S))
    }
}

/// Triggers that the run sent and the store has not put in the index yet.
pub(crate) type Queue = Arc<Mutex<Vec<Trigger>>>;

impl crate::StoreHandle {
    /// Takes one bundle trigger. Never blocks and does no file work: the store adds the `pending`
    /// entry and writes the bundle later. Call it before the open-incident onset is cleared
    /// ([`crate::StoreHandle::set_open_incident`]): from this call on the pass keeps its days.
    pub fn evidence(&self, t: Trigger) {
        self.incident.evidence.lock().unwrap_or_else(|e| e.into_inner()).push(t);
    }

    /// The onset of the open incident of the live session (the watch of ADR 0013 D3 rule 2);
    /// `None` when none is open. The summary job skips that incident (ADR 0018 D2 rule 2).
    pub fn open_incident(&self) -> Option<DateTime<Utc>> {
        *self.incident.watch().borrow()
    }
}

/// Takes one trigger in the session dir `dir`: a `pending` entry, the bundle, then the entry state.
pub(crate) fn process(dir: &Path, t: &Trigger, now: DateTime<Utc>, disk_mode: bool) -> io::Result<()> {
    process_with(dir, t, now, disk_mode, None)
}

/// [`process`] in disk mode (no bundle file): the `pending` entry as the store adds it, for the
/// tests of the services that read the index.
#[cfg(any(test, feature = "test-util"))]
pub fn add_entry_for_test(dir: &Path, t: &Trigger, now: DateTime<Utc>) -> io::Result<()> {
    process(dir, t, now, true)
}

/// [`process`]; `gap_until`: the run stopped with the outage open and started again then (D4 rule 4).
pub(crate) fn process_with(
    dir: &Path,
    t: &Trigger,
    now: DateTime<Utc>,
    disk_mode: bool,
    gap_until: Option<DateTime<Utc>>,
) -> io::Result<()> {
    let key = index::update(dir, |i| {
        index::expire(i, now);
        index::add_pending(i, dir, t)
    })?;
    let (from, to) = match gap_until {
        Some(_) => (t.window().0, t.end),
        None => t.window(),
    };
    let out = if disk_mode {
        Outcome::NotWritten(NotWrittenReason::DiskMode)
    } else if index::over_mark_limit(&index::read(dir)?, t) {
        tracing::warn!(key = %key, "evidence: {MARK_BUNDLES_PER_DAY} mark bundles on this day already; this mark is recorded without a bundle");
        Outcome::NotWritten(NotWrittenReason::MarkLimit)
    } else {
        let plan = write::Plan {
            key: &key,
            kind: t.kind,
            from,
            to,
            onset: t.onset,
            end: if t.kind == EvidenceKind::Mark { t.onset } else { t.end },
            live: t.live.clone(),
            head: head::read(dir, &key),
            gap_until,
        };
        let built = write::build(dir, &plan)?;
        if index::over_day_limit(&index::read(dir)?, t, built.gz.len() as u64) {
            Outcome::NotWritten(NotWrittenReason::DailyLimit)
        } else {
            write::put(dir, &format!("{key}.json.gz"), &built.gz)?;
            Outcome::Written { bytes: built.gz.len() as u64, over_target: built.over_target }
        }
    };
    index::update(dir, |i| index::finish(i, &key, &out, now))?;
    head::remove(dir, &key);
    Ok(())
}

/// Makes `evidence/` and `evidence/read/`, on Unix with mode 0750 (ADR 0018 D1 rule 3).
pub(crate) fn make_dirs(session_dir: &Path) -> io::Result<()> {
    let dir = index::dir_of(session_dir);
    let read = dir.join(READ_DIR);
    create_with_mode(&dir, &read, DIR_MODE)
}

/// Creates `read` and its parents, then sets `mode` on `dir` and `read`, also when they exist.
#[cfg(unix)]
fn create_with_mode(dir: &Path, read: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(mode).create(read)?;
    for d in [dir, read] {
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

/// No directory mode: the dirs get the default rights of the parent.
#[cfg(not(unix))]
fn create_with_mode(_dir: &Path, read: &Path, _mode: u32) -> io::Result<()> {
    std::fs::create_dir_all(read)
}

/// The days of the live session that the bundle work needs (ADR 0018 D4 rule 2): the queued
/// triggers and the `pending` entries, from - 120 s to `to`, at most `max_days` days each.
pub(crate) fn protected_days(session_dir: &Path, queue: &Queue, now: DateTime<Utc>, max_days: u32) -> Vec<(NaiveDate, NaiveDate)> {
    let mut spans: Vec<(DateTime<Utc>, DateTime<Utc>)> =
        queue.lock().unwrap_or_else(|e| e.into_inner()).iter().map(Trigger::window).collect();
    spans.extend(index::read(session_dir).map(|i| index::pending_windows(&i, now)).unwrap_or_default());
    spans
        .into_iter()
        .map(|(from, to)| {
            let first = (from - TimeDelta::seconds(BEFORE_ONSET_S)).date_naive();
            let cap = first + chrono::Days::new(u64::from(max_days.max(1)) - 1);
            (first, to.date_naive().min(cap))
        })
        .collect()
}

/// The bundle work of one writer, on its maintenance step (about once per second).
pub(crate) struct Driver {
    dir: PathBuf,
    clock: Arc<dyn crate::Clock>,
    rt: tokio::runtime::Handle,
    queue: Queue,
    later: Waiting,
    onset: tokio::sync::watch::Receiver<Option<DateTime<Utc>>>,
    started: Option<DateTime<Utc>>,
    running: Option<mpsc::Receiver<()>>,
    head_done: Option<DateTime<Utc>>,
    last_expire: Option<Instant>,
}

impl Driver {
    pub(crate) fn new(dir: PathBuf, clock: Arc<dyn crate::Clock>, rt: tokio::runtime::Handle, shared: &crate::retention::Incident) -> Self {
        let (queue, later, onset) = (shared.evidence.clone(), shared.later.clone(), shared.watch());
        if let Err(e) = make_dirs(&dir) {
            tracing::warn!(dir = %crate::session_id::journal_dir(&dir), error = %crate::session_id::journal_error(&index::dir_of(&dir), &e), "evidence: cannot make the evidence dirs");
        }
        Self { dir, clock, rt, queue, later, onset, started: None, running: None, head_done: None, last_expire: None }
    }

    /// Starts the next job when none runs: recovery at open, then queued triggers, then the head
    /// part of an open incident, then the expiry of old `pending` entries.
    pub(crate) fn tick(&mut self, disk_mode: bool) {
        let now = self.clock.now();
        self.release(Some(now));
        if let Some(rx) = &self.running {
            if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                return;
            }
            self.running = None;
        }
        let dir = self.dir.clone();
        if self.started.is_none() {
            self.started = Some(now);
            return self.spawn(move || head::recover(&dir, now, now, disk_mode));
        }
        let next = self.queue.lock().unwrap_or_else(|e| e.into_inner()).first().cloned();
        if let Some(t) = next {
            let queue = self.queue.clone();
            return self.spawn(move || take(&dir, &queue, &t, now, disk_mode));
        }
        let onset = *self.onset.borrow();
        if let Some(o) = onset.filter(|o| now - *o >= HEAD_AT && self.head_done != Some(*o)) {
            self.head_done = Some(o);
            return self.spawn(move || head::write_head(&dir, o).map(drop));
        }
        if self.last_expire.is_none_or(|t| t.elapsed() >= EXPIRE_EVERY) {
            self.last_expire = Some(Instant::now());
            self.spawn(move || index::update(&dir, |i| index::expire(i, now)).map(drop));
        }
    }

    /// Puts the triggers whose window ended (None: all) in the queue.
    fn release(&self, now: Option<DateTime<Utc>>) {
        let due = later::take_due(&self.later, now);
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).extend(due);
    }

    /// The session ends, and its last lines are in the files: writes the bundles of all triggers
    /// that wait, with what is on the disk now (task 0607). None: nothing is left to do.
    pub(crate) fn close(&mut self, disk_mode: bool) -> Option<tokio::task::JoinHandle<()>> {
        self.release(None);
        let running = self.running.take();
        if running.is_none() && self.queue.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
            return None;
        }
        let (dir, queue, now) = (self.dir.clone(), self.queue.clone(), self.clock.now());
        Some(self.rt.spawn_blocking(move || {
            if let Some(rx) = running {
                let _ = rx.recv(); // the job of the last tick can hold the first trigger
            }
            loop {
                let next = queue.lock().unwrap_or_else(|e| e.into_inner()).first().cloned();
                let Some(t) = next else { return };
                if let Err(e) = take(&dir, &queue, &t, now, disk_mode) {
                    tracing::warn!(error = %e, "evidence: a bundle was not written at the end of the session");
                }
            }
        }))
    }

    fn spawn(&mut self, job: impl FnOnce() -> io::Result<()> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.running = Some(rx);
        self.rt.spawn_blocking(move || {
            if let Err(e) = job() {
                tracing::warn!(error = %e, "evidence: bundle work failed; a pending entry runs again at the next open");
            }
            let _ = tx.send(());
        });
    }
}

/// One queued trigger: its `pending` entry first, then it leaves the queue, then the bundle. So
/// its days stay protected the whole time.
fn take(dir: &Path, queue: &Queue, t: &Trigger, now: DateTime<Utc>, disk_mode: bool) -> io::Result<()> {
    let added = index::update(dir, |i| index::add_pending(i, dir, t));
    let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = q.iter().position(|x| x == t) {
        q.remove(k);
    }
    drop(q);
    added?;
    process(dir, t, now, disk_mode)
}

#[cfg(test)]
mod compat_tests;
#[cfg(test)]
mod log_tests;
#[cfg(test)]
mod redact_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod write_tests;
