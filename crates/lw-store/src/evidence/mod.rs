//! The incident evidence bundle (ADR 0018): a redacted copy of the stored lines around an incident.
//!
//! The run sends one [`Trigger`] ([`crate::StoreHandle::evidence`]); it waits in a queue that the
//! retention pass reads as protected (D4 rule 2) until the store has added its `pending` index
//! entry. The [`Driver`] runs on the writer's maintenance step and does the file work on a
//! blocking task of its own: never in the tick loop or a writer step. lw-store calls no lw-core
//! rule: `network_caused` and the live mark come in the trigger.

mod closed; // task 0610
mod collect;
mod cut;
mod files;
mod head;
pub(crate) mod index;
pub(crate) mod jobs;
mod later;
mod left; // task 0610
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

use crate::model::{EvidenceEntry, EvidenceKind, EvidenceLive, EvidenceStatus, NotWrittenReason};
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use index::Outcome;
use jobs::Order;
use limits::{AFTER_END_S, BEFORE_ONSET_S, DIR_MODE, EXPIRE_EVERY, HEAD_AT};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

/// `<session>/evidence`, and its `read/` marks (ADR 0018 D1).
pub const EVIDENCE_DIR: &str = "evidence";
pub const READ_DIR: &str = "read";

/// What a warning about a failed build says of its `pending` entry.
const TRIED_AGAIN: &str =
    "its entry stays pending; an open of the session or, after its close, the recovery tries again until 1 h after the window";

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

/// [`process`] with the bundle file: for the tests of the routes that give a bundle to a reader.
#[cfg(any(test, feature = "test-util"))]
pub fn write_bundle_for_test(dir: &Path, t: &Trigger, now: DateTime<Utc>) -> io::Result<()> {
    process(dir, t, now, false)
}

/// The session dir `dir` as a killed run leaves it: the entry of `t`, and no bundle.
#[cfg(test)]
pub(crate) fn add_pending_for_test(dir: &Path, t: &Trigger) {
    make_dirs(dir).unwrap();
    index::update(dir, |i| index::add_pending(i, dir, t)).unwrap();
}

/// A build of another session: no other build starts until the drop.
#[cfg(test)]
pub(crate) fn hold_turn_for_test() -> jobs::Turn {
    jobs::turn(Order::First)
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
    let taken = index::update(dir, |i| Taken::add(i, dir, t.clone()))?;
    build(dir, &taken.key, t, now, disk_mode, gap_until, Order::First)
}

/// A trigger with its `pending` entry, until its build ends.
struct Taken {
    key: String,
    t: Trigger,
    _held: jobs::Held,
}

impl Taken {
    fn add(idx: &mut crate::model::EvidenceIndex, dir: &Path, t: Trigger) -> Self {
        let key = index::add_pending(idx, dir, &t);
        Self { _held: jobs::Held::new(dir, &key), key, t }
    }
}

/// Waits for its turn, then writes the bundle of the `pending` entry `key` and the entry state. An
/// entry that is not `pending` is done: nothing to do.
fn build(
    dir: &Path,
    key: &str,
    t: &Trigger,
    now: DateTime<Utc>,
    disk_mode: bool,
    gap_until: Option<DateTime<Utc>>,
    order: Order,
) -> io::Result<()> {
    let _turn = jobs::turn(order);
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

/// The days of one session that the bundle work needs (ADR 0018 D4 rule 2): the queued triggers (the
/// live session has a queue) and the `pending` entries, from - 120 s to `to`, at most `max_days` days
/// each. An old entry counts only while it has a builder, or its session has a job.
pub(crate) fn protected_days(session_dir: &Path, queue: Option<&Queue>, now: DateTime<Utc>, max_days: u32) -> Vec<(NaiveDate, NaiveDate)> {
    // The queue before the index: a trigger leaves the queue after its entry is there.
    let mut spans: Vec<(DateTime<Utc>, DateTime<Utc>)> =
        queue.map(|q| q.lock().unwrap_or_else(|e| e.into_inner()).iter().map(Trigger::window).collect()).unwrap_or_default();
    let (has_job, held) = (jobs::has_job(session_dir), jobs::held_keys(session_dir));
    let is_needed = |e: &EvidenceEntry| has_job || held.contains(&e.key) || !index::is_old(e, now);
    let needed = entries(session_dir).into_iter().filter(|e| e.status == EvidenceStatus::Pending && is_needed(e));
    spans.extend(needed.map(|e| (e.from, e.to)));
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
    /// The recovery of the closed sessions of the data dir.
    closed: closed::Walk,
    _open: jobs::OpenSession,
}

impl Driver {
    pub(crate) fn new(dir: PathBuf, clock: Arc<dyn crate::Clock>, rt: tokio::runtime::Handle, shared: &crate::retention::Incident) -> Self {
        let (queue, later, onset) = (shared.evidence.clone(), shared.later.clone(), shared.watch());
        if let Err(e) = make_dirs(&dir) {
            tracing::warn!(dir = %crate::session_id::journal_dir(&dir), error = %crate::session_id::journal_error(&index::dir_of(&dir), &e), "evidence: cannot make the evidence dirs");
        }
        Self {
            _open: jobs::OpenSession::new(&dir),
            closed: closed::Walk::default(),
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
    /// part of an open incident, then the end of `pending` entries that no build ended. The recovery
    /// of closed sessions has a job of its own.
    pub(crate) fn tick(&mut self, disk_mode: bool) {
        let now = self.clock.now();
        self.release(Some(now));
        if let Some(data_dir) = self.dir.parent() {
            self.closed.tick(data_dir, &self.clock, &self.rt, disk_mode);
        }
        if let Some(rx) = &self.running {
            if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                return;
            }
            self.running = None;
        }
        let dir = self.dir.clone();
        if self.started.is_none() {
            self.started = Some(now);
            let (earlier, pending) = (jobs::earlier(&dir), left::pending_keys(&dir));
            return self.spawn(move || {
                earlier.wait();
                head::recover(&dir, &pending, now, now, disk_mode)
            });
        }
        if !self.queue.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
            let (queue, moving) = (self.queue.clone(), self.moving.clone());
            return self.spawn(move || {
                let moved = move_first(&dir, &queue, &moving, 1);
                moved.iter().try_for_each(|m| build(&dir, &m.key, &m.t, now, disk_mode, None, Order::First))
            });
        }
        let onset = *self.onset.borrow();
        if let Some(o) = onset.filter(|o| now - *o >= HEAD_AT && self.head_done != Some(*o)) {
            self.head_done = Some(o);
            return self.spawn(move || head::write_head(&dir, o).map(drop));
        }
        if self.last_expire.is_none_or(|t| t.elapsed() >= EXPIRE_EVERY) {
            self.last_expire = Some(Instant::now());
            self.spawn(move || left::settle(&dir, now, Order::First).map(drop));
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
        let moved = move_first(&dir, &self.queue, &self.moving, count);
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
            for m in moved {
                if let Err(e) = build(&dir, &m.key, &m.t, now, disk_mode, None, Order::First) {
                    tracing::warn!(error = %e, "evidence: a bundle was not written at the end of the session; {TRIED_AGAIN}");
                }
            }
        });
    }

    fn spawn(&mut self, job: impl FnOnce() -> io::Result<()> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.running = Some(rx);
        self.rt.spawn_blocking(move || {
            if let Err(e) = job() {
                tracing::warn!(error = %e, "evidence: bundle work failed; for a bundle, {TRIED_AGAIN}");
            }
            let _ = tx.send(());
        });
    }
}

/// Gives the first `count` triggers of the queue their `pending` entries, then takes them out of the
/// queue: their days stay protected the whole time. Gives them with their keys. On an error they
/// leave the queue too, and their bundles are lost: an index that cannot be written must not stop the
/// later ones.
fn move_first(dir: &Path, queue: &Queue, moving: &Mutex<()>, count: usize) -> Vec<Taken> {
    let _one_at_a_time = moving.lock().unwrap_or_else(|e| e.into_inner());
    let first: Vec<Trigger> = queue.lock().unwrap_or_else(|e| e.into_inner()).iter().take(count).cloned().collect();
    if first.is_empty() {
        return Vec::new();
    }
    let n = first.len();
    let taken = index::update(dir, |i| first.into_iter().map(|t| Taken::add(i, dir, t)).collect::<Vec<_>>());
    queue.lock().unwrap_or_else(|e| e.into_inner()).drain(..n);
    taken.unwrap_or_else(|e| {
        tracing::warn!(bundles = n, error = %e, "evidence: a trigger got no index entry; its bundle is lost");
        Vec::new()
    })
}

#[cfg(test)]
mod compat_tests;
#[cfg(test)]
mod driver_tests;
#[cfg(test)]
mod log_tests;
#[cfg(test)]
mod redact_rules_tests; // task 0751
#[cfg(test)]
mod redact_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod write_tests;
