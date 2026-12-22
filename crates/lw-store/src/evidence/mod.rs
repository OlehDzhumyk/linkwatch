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
pub(crate) mod jobs;
mod later;
mod limits;
mod redact;
mod report;
mod write;

pub use files::{is_read, mark_read, read_bundle, read_index, valid_key};
pub use jobs::finish_bundles;
#[cfg(any(test, feature = "test-util"))]
pub use jobs::hold_for_test;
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

/// One trigger with no gap, in one step ([`process_with`]): for the tests.
#[cfg(any(test, feature = "test-util"))]
pub(crate) fn process(dir: &Path, t: &Trigger, now: DateTime<Utc>, disk_mode: bool) -> io::Result<()> {
    process_with(dir, t, now, disk_mode, None)
}

/// [`process`] in disk mode (no bundle file): the `pending` entry as the store adds it, for the
/// tests of the services that read the index.
#[cfg(any(test, feature = "test-util"))]
pub fn add_entry_for_test(dir: &Path, t: &Trigger, now: DateTime<Utc>) -> io::Result<()> {
    process(dir, t, now, true)
}

/// Takes one trigger in the session dir `dir`: a `pending` entry, the bundle, then the entry state.
/// `gap_until`: the run stopped with the outage open and started again then (D4 rule 4).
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
    build(dir, &key, t, now, disk_mode, gap_until)
}

/// Writes the bundle of the `pending` entry `key`, then the entry state. An entry that is not
/// `pending` is done: nothing to do.
fn build(dir: &Path, key: &str, t: &Trigger, now: DateTime<Utc>, disk_mode: bool, gap_until: Option<DateTime<Utc>>) -> io::Result<()> {
    if !index::is_pending(&index::read(dir)?, key) {
        return Ok(());
    }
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
            key,
            kind: t.kind,
            from,
            to,
            onset: t.onset,
            end: if t.kind == EvidenceKind::Mark { t.onset } else { t.end },
            live: t.live.clone(),
            head: head::read(dir, key),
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
    index::update(dir, |i| index::finish(i, key, &out, now))?;
    head::remove(dir, key);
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
    /// Held while triggers go from the queue to the index, so each gets one entry.
    moving: Arc<Mutex<()>>,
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
        Self {
            dir,
            clock,
            rt,
            queue,
            moving: Arc::default(),
            later,
            onset,
            started: None,
            running: None,
            head_done: None,
            last_expire: None,
        }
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
            let earlier = jobs::earlier(&dir);
            return self.spawn(move || {
                earlier.wait();
                head::recover(&dir, now, now, disk_mode)
            });
        }
        if !self.queue.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
            let (queue, moving) = (self.queue.clone(), self.moving.clone());
            return self.spawn(move || {
                let moved = move_first(&dir, &queue, &moving, 1, now)?;
                moved.iter().try_for_each(|(key, t)| build(&dir, key, t, now, disk_mode, None))
            });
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

    /// The session ends, and its last lines are in the files. Each trigger that waits gets its
    /// `pending` entry now; a job writes the bundles with what is on the disk. The close does not wait
    /// for this job, so the next session opens at once (task 0607, [`jobs`]).
    pub(crate) fn close(&mut self, disk_mode: bool) {
        self.release(None);
        let (dir, now, running) = (self.dir.clone(), self.clock.now(), self.running.take());
        let count = self.queue.lock().unwrap_or_else(|e| e.into_inner()).len();
        let moved = move_first(&dir, &self.queue, &self.moving, count, now).unwrap_or_else(|e| {
            tracing::warn!(bundles = count, error = %e, "evidence: no index entry at the end of the session; these bundles are lost");
            Vec::new()
        });
        if running.is_none() && moved.is_empty() {
            return;
        }
        let (earlier, job) = (jobs::earlier(&dir), jobs::Job::start(&dir));
        self.rt.spawn_blocking(move || {
            let _job = job;
            earlier.wait();
            if let Some(rx) = running {
                let _ = rx.recv(); // the job of the last tick
            }
            for (key, t) in moved {
                if let Err(e) = build(&dir, &key, &t, now, disk_mode, None) {
                    tracing::warn!(error = %e, "evidence: a bundle was not written at the end of the session; its entry stays pending, and only an open of the same session within 1 h tries again");
                }
            }
        });
    }

    fn spawn(&mut self, job: impl FnOnce() -> io::Result<()> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.running = Some(rx);
        self.rt.spawn_blocking(move || {
            if let Err(e) = job() {
                tracing::warn!(error = %e, "evidence: bundle work failed; a pending entry runs again only at an open of the same session within 1 h");
            }
            let _ = tx.send(());
        });
    }
}

/// Gives the first `count` triggers of the queue their `pending` entries, then takes them out of the
/// queue: their days stay protected the whole time. Gives the key of each. On an error they leave the
/// queue too: an index that cannot be written must not stop the later triggers.
fn move_first(dir: &Path, queue: &Queue, moving: &Mutex<()>, count: usize, now: DateTime<Utc>) -> io::Result<Vec<(String, Trigger)>> {
    let _one_at_a_time = moving.lock().unwrap_or_else(|e| e.into_inner());
    let first: Vec<Trigger> = queue.lock().unwrap_or_else(|e| e.into_inner()).iter().take(count).cloned().collect();
    if first.is_empty() {
        return Ok(Vec::new());
    }
    let keys = index::update(dir, |i| {
        index::expire(i, now);
        first.iter().map(|t| index::add_pending(i, dir, t)).collect::<Vec<_>>()
    });
    queue.lock().unwrap_or_else(|e| e.into_inner()).drain(..first.len());
    Ok(keys?.into_iter().zip(first).collect())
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
