//! Retention of old session data (task 0326, ADR 0013): with `[storage.retention]` set, the store
//! keeps the whole data dir inside an age limit and a byte budget by deleting whole UTC days,
//! oldest first. With no retention key nothing runs here and nothing is deleted.
//!
//! The pass runs on a blocking task of its own, never in the tick loop or the writer step: at
//! open (the first `maintain`), every `RETENTION_EVERY`, and when the disk check finds free space
//! below `min_free_bytes`. Only the writer runs it, and the writer holds `<data_dir>/.lock`, so
//! two processes never delete at the same time; `close` waits for a running pass before the lock
//! goes. The age job of `stable` runs on the serial low-priority queue of the process when the
//! run set it (`StoreHandle::set_heavy_queue`, ADR 0013 D3 guard 4), else on that task too.

mod bundles;
mod clock_state;
mod limits;
mod plan;
mod protect;
mod scan;
mod state_file;

use crate::limits::{AHEAD_PROTECT, OPEN_LIST_FOR, PROTECT_OPEN_MAX_DAYS, RETENTION_EVERY, RETENTION_LOW_SPACE_EVERY};
use crate::model::{EventKind, Record, Retention, RetentionDeletion, RetentionEvent, RetentionRule};
use crate::writer::WriterInit;
use crate::{Clock, FreeSpaceFn, SyncCheck};
use chrono::{DateTime, NaiveDate, Utc};
use clock_state::Reading;
use state_file::Saved;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// Runs one job on the serial low-priority queue of the process (ADR 0013 D5 rule 8); `false` when
/// the queue is gone. The run makes the queue (`lw-run`, `heavy_queue`) and hands it in with
/// [`crate::StoreHandle::set_heavy_queue`].
pub type HeavySubmit = Arc<dyn Fn(Box<dyn FnOnce() + Send>) -> bool + Send + Sync>;

/// What the run sends to the passes: the onset of the open incident of the live session (ADR 0013
/// D3 rule 2) and the queue of the stable-mode age job (D3 guard 4).
#[derive(Clone)]
pub(crate) struct Incident {
    onset: watch::Sender<Option<DateTime<Utc>>>,
    queue: Arc<Mutex<Option<HeavySubmit>>>,
    /// Bundle triggers not in the index yet (ADR 0018 D4 rule 2): their days are protected.
    pub(crate) evidence: crate::evidence::Queue,
    /// Bundle triggers whose window has not ended (task 0607).
    pub(crate) later: crate::evidence::Waiting,
}

impl Default for Incident {
    fn default() -> Self {
        Self { onset: watch::channel(None).0, queue: Arc::default(), evidence: Arc::default(), later: Arc::default() }
    }
}

impl Incident {
    fn borrow(&self) -> Option<DateTime<Utc>> {
        *self.onset.borrow()
    }

    /// The onset as the bundle driver reads it (ADR 0018 D4 rule 3).
    pub(crate) fn watch(&self) -> watch::Receiver<Option<DateTime<Utc>>> {
        self.onset.subscribe()
    }

    fn queue(&self) -> Option<HeavySubmit> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Replaceable dependencies of the retention pass.
#[derive(Clone)]
pub(crate) struct Hooks {
    /// The clock is in sync (ADR 0013 D3 guard 2): a time daemon proves a sync; no
    /// proof, no daemon or not Linux is "not in sync". Called at each pass.
    pub synced: SyncCheck,
    /// CLOCK_BOOTTIME in whole seconds.
    pub boot_s: Arc<dyn Fn() -> u64 + Send + Sync>,
    pub boot_id: Arc<dyn Fn() -> String + Send + Sync>,
    pub incident: Incident,
    pub every: Duration,
}

impl Hooks {
    pub(crate) fn new(synced: SyncCheck) -> Self {
        Self {
            synced,
            boot_s: Arc::new(|| crate::clock::boot_ns() / 1_000_000_000),
            boot_id: Arc::new(crate::clock::boot_id),
            incident: Incident::default(),
            every: RETENTION_EVERY,
        }
    }
}

impl crate::StoreHandle {
    /// The onset of the open incident of the live session; `None` after it ended and its bundle
    /// was written. The retention pass keeps up to 3 days from 120 s before it. Never blocks.
    pub fn set_open_incident(&self, onset: Option<DateTime<Utc>>) {
        self.incident.onset.send_replace(onset);
    }

    /// The serial low-priority queue for the age job of `stable` (ADR 0013 D3 guard 4). Without
    /// it the pass deletes the age days on its own blocking task (tests, before the run sets it).
    pub fn set_heavy_queue(&self, submit: HeavySubmit) {
        *self.incident.queue.lock().unwrap_or_else(|e| e.into_inner()) = Some(submit);
    }
}

/// The last saved retention state of `data_dir`, as the event of a pass with no deletion (for
/// `linkwatch check`). `None`: retention never ran there.
pub fn status(data_dir: &Path) -> Option<RetentionEvent> {
    state_file::read(data_dir).map(|s| event_of(&s, Vec::new()))
}

/// True when a retention pass ever ran in `data_dir` (its state file is there): only then can a
/// day of a session be missing because it was deleted (ADR 0013 D4).
pub fn ran(data_dir: &Path) -> bool {
    data_dir.join(state_file::STATE_FILE).is_file()
}

fn event_of(s: &Saved, deleted: Vec<RetentionDeletion>) -> RetentionEvent {
    RetentionEvent {
        clock: s.clock,
        since: Some(s.since_wall),
        until: clock_state::hold_until(s),
        ahead_days: s.ahead.as_ref().map(|a| a.days),
        age_backlog_days: s.age_backlog_days,
        deleted,
        over_budget_bytes: s.over_budget_bytes,
        ahead_at: s.ahead.as_ref().map(|a| a.at),
    }
}

/// The writer's side: starts passes and takes their events. Holds nothing when retention is off.
pub(crate) struct Runner {
    engine: Option<Arc<Mutex<Engine>>>,
    rt: tokio::runtime::Handle,
    every: Duration,
    running: Option<mpsc::Receiver<Option<RetentionEvent>>>,
    last: Option<Instant>,
    last_low: Option<Instant>,
    /// The age job on the queue: its event, and whether one waits or runs (one at a time).
    age_job: (mpsc::Sender<Option<RetentionEvent>>, mpsc::Receiver<Option<RetentionEvent>>),
    age_pending: Arc<std::sync::atomic::AtomicBool>,
    /// Where the run puts the queue handle.
    shared: Incident,
    /// The bundle work (ADR 0018), also with retention off.
    evidence: crate::evidence::Driver,
}

impl Runner {
    pub(crate) fn new(i: &WriterInit) -> Self {
        let engine = i.cfg.retention.is_on().then(|| {
            Arc::new(Mutex::new(Engine {
                data_dir: i.data_dir.clone(),
                live: i.dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                retention: i.cfg.retention.clone(),
                min_free_bytes: i.cfg.min_free_bytes,
                hooks: i.hooks.retention.clone(),
                clock: i.hooks.clock.clone(),
                free_space: i.hooks.free_space.clone(),
                live_last: i.last_day,
                open: None,
                saved: None,
                closed: false,
            }))
        });
        Self {
            engine,
            rt: i.rt.clone(),
            every: i.hooks.retention.every,
            running: None,
            last: None,
            last_low: None,
            age_job: mpsc::channel(),
            age_pending: Arc::default(),
            shared: i.hooks.retention.incident.clone(),
            evidence: crate::evidence::Driver::new(i.dir.clone(), i.hooks.clock.clone(), i.rt.clone(), &i.hooks.retention.incident),
        }
    }

    /// Called by `Writer::maintain` (about once per second). Starts a pass when one is due and
    /// none runs; returns the `Retention` event of a pass that finished.
    pub(crate) fn tick(&mut self, low_space: bool) -> Option<Record> {
        self.evidence.tick(low_space);
        let engine = self.engine.clone()?;
        if let Ok(ev) = self.age_job.1.try_recv() {
            return ev.map(|e| Record::Event(EventKind::Retention(e)));
        }
        let mut out = None;
        if let Some(rx) = &self.running {
            match rx.try_recv() {
                Ok(ev) => out = ev.map(|e| Record::Event(EventKind::Retention(e))),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
            self.running = None;
        }
        let hourly = self.last.is_none_or(|t| t.elapsed() >= self.every);
        let low = low_space && self.last_low.is_none_or(|t| t.elapsed() >= RETENTION_LOW_SPACE_EVERY);
        if hourly || low {
            let now = Instant::now();
            self.last = Some(now);
            if low {
                self.last_low = Some(now);
            }
            let (tx, rx) = mpsc::channel();
            self.running = Some(rx);
            let job = AgeJob { queue: self.shared.queue(), tx: self.age_job.0.clone(), pending: self.age_pending.clone() };
            self.rt.spawn_blocking(move || {
                let _ = tx.send(hourly_pass(&engine, job));
            });
        }
        out
    }

    /// The bundle work that is left at the end of the session ([`crate::evidence::Driver::close`]).
    pub(crate) fn close_evidence(&mut self, low_space: bool) {
        self.evidence.close(low_space);
    }

    /// Waits for a running pass, writes the clock pair and runs no pass after it.
    pub(crate) fn close(&mut self) {
        if let Some(e) = &self.engine {
            e.lock().unwrap_or_else(|e| e.into_inner()).close();
        }
    }
}

impl Drop for Runner {
    /// The writer drops the data dir lock after this: no pass may run on without it.
    fn drop(&mut self) {
        self.close();
    }
}

/// The state of the passes of one writer.
struct Engine {
    data_dir: PathBuf,
    live: String,
    retention: Retention,
    min_free_bytes: u64,
    hooks: Hooks,
    clock: Arc<dyn Clock>,
    free_space: FreeSpaceFn,
    /// The newest day of the live session before its first record (`recover`).
    live_last: Option<NaiveDate>,
    /// Guard 1: the newest day file before the first record, and CLOCK_BOOTTIME of the first pass.
    open: Option<(Option<NaiveDate>, u64)>,
    saved: Option<Saved>,
    closed: bool,
}

impl Engine {
    fn reading(&self) -> Reading {
        Reading { synced: (self.hooks.synced)(), wall: self.clock.now(), boot_s: (self.hooks.boot_s)(), boot_id: (self.hooks.boot_id)() }
    }

    fn close(&mut self) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        let r = self.reading();
        if let Some(s) = self.saved.as_mut().filter(|s| s.boot_id == r.boot_id) {
            (s.wall, s.boot_s) = (r.wall, r.boot_s);
            if let Err(e) = state_file::write(&self.data_dir, s) {
                tracing::warn!(error = %e, "retention: cannot write the state file at close");
            }
        }
    }

    /// One pass. Returns the event to write when it deleted or changed the clock state.
    #[cfg(test)]
    fn pass(&mut self) -> Option<RetentionEvent> {
        self.pass_with(false).0
    }

    /// [`Engine::pass`]. `defer_age`: in `stable` the age days are left to a job on the queue
    /// (ADR 0013 D3 guard 4); the second value says that such a job is wanted (old days wait).
    fn pass_with(&mut self, defer_age: bool) -> (Option<RetentionEvent>, bool) {
        if self.closed {
            return (None, false);
        }
        let r = self.reading();
        let mut list = scan::list(&self.data_dir);
        let found = bundles::list(&self.data_dir);
        list.other_bytes += found.other_bytes; // review 0326 r3 f4: index, read marks, head files
        let first = self.open.is_none();
        if first {
            // The list before the first record: this session's newest day from `recover`, the
            // others as they are (no other writer runs on this data dir).
            let others = list.days.iter().filter(|d| d.session != self.live).map(|d| d.day).max();
            self.open = Some((others.max(self.live_last), r.boot_s));
        }
        let (open_newest, open_boot_s) = self.open.unwrap_or((None, r.boot_s));
        let prev = self.saved.take().or_else(|| state_file::read(&self.data_dir));
        let mut s = clock_state::advance(prev.as_ref(), &r, open_newest.filter(|_| first));
        s.reserved.clear();
        let newest = if r.boot_s.saturating_sub(open_boot_s) < OPEN_LIST_FOR.as_secs() { open_newest } else { list.newest() };
        let (deleted, wanted) = self.delete((&list, &found), &mut s, newest, &r, defer_age);
        s.last_newest_day = list.newest();
        let changed = prev
            .as_ref()
            .is_none_or(|p| (p.clock, p.ahead.is_some(), p.over_budget_bytes) != (s.clock, s.ahead.is_some(), s.over_budget_bytes));
        if let Err(e) = state_file::write(&self.data_dir, &s) {
            tracing::warn!(error = %e, "retention: cannot write the state file");
        }
        let ev = (changed || !deleted.is_empty()).then(|| event_of(&s, deleted));
        self.saved = Some(s);
        (ev, wanted)
    }

    /// Plans with the claims of the days to delete, reserves the age days, then unlinks. When
    /// the reservation cannot be written, it plans again with no age day (budget and free space
    /// still delete).
    fn delete(
        &self,
        (list, found): (&scan::Listing, &bundles::Listing),
        s: &mut Saved,
        newest: Option<NaiveDate>,
        r: &Reading,
        defer_age: bool,
    ) -> (Vec<RetentionDeletion>, bool) {
        let mut allow = clock_state::allowance(s);
        let deferred = defer_age && !allow.capped && allow.days > 0;
        if deferred {
            allow.days = 0;
        }
        let d0 = s.ahead.as_ref().and(s.pre_step_newest_day);
        let keep_d0 = s.ahead.as_ref().is_some_and(|a| a.stable_s < AHEAD_PROTECT.as_secs());
        let mut age = plan::AgeLimit { days: allow.days, d0, keep_d0, bundles: !allow.capped && allow.days > 0 };
        let mut claimed = Claimed { days: list.days.clone(), tried: vec![false; list.days.len()], claims: Vec::new() };
        self.hold_bundle_days(&mut claimed.days, r.wall);
        let plan = loop {
            let p = self.plan_claimed((list, &found.bundles), &mut claimed, newest, r, age);
            if self.reserve(&p, &claimed.days, s, allow.capped) {
                break p;
            }
            (age.days, age.bundles) = (0, false);
        };
        (s.age_backlog_days, s.over_budget_bytes) = (plan.age_backlog_days, plan.over_budget_bytes);
        if !keep_d0 && plan.backlog_before_d0 == 0 {
            s.ahead = None; // ADR 0013 D3 guard 6: 7 stable days passed and no older day waits
        }
        // Bundles first: a reader of the event takes the rule of the last day of a session.
        let gone_bundles = plan.bundles.iter().map(|&(k, rule)| bundles::unlink(&found.bundles[k], &found.files[k], rule));
        let out = gone_bundles.chain(plan.delete.iter().map(|&(k, rule)| unlink(&claimed.days[k], &list.files[k], rule))).collect();
        drop(claimed);
        (out, deferred && (plan.age_backlog_days > 0 || plan.bundle_age_waits))
    }

    /// Holds the days that the bundle work of each session needs, also of a closed one (task 0610).
    fn hold_bundle_days(&self, days: &mut [plan::Day], now: DateTime<Utc>) {
        let sessions: std::collections::BTreeSet<String> = days.iter().map(|d| d.session.clone()).collect();
        for s in sessions {
            let queue = (s == self.live).then_some(&self.hooks.incident.evidence);
            let needed = crate::evidence::protected_days(&self.data_dir.join(&s), queue, now, PROTECT_OPEN_MAX_DAYS);
            protect::pending(days, &s, &needed);
        }
    }

    /// The plan whose days are all claimed: a day whose claim fails is marked and planned again.
    fn plan_claimed(
        &self,
        (list, bundles): (&scan::Listing, &[bundles::Bundle]),
        c: &mut Claimed,
        newest: Option<NaiveDate>,
        r: &Reading,
        age: plan::AgeLimit,
    ) -> plan::Plan {
        // Free space first, then the onset: an onset set before a disk change is always seen.
        let free = (self.free_space)(&self.data_dir);
        let incident = self.hooks.incident.borrow();
        loop {
            let protect =
                protect::Protect { today: r.wall.date_naive(), live: &self.live, live_newest: list.newest_of(&self.live), incident };
            let input = plan::Input {
                cfg: &self.retention,
                min_free_bytes: self.min_free_bytes,
                days: &c.days,
                bundles,
                other_bytes: list.other_bytes,
                protect,
                newest,
                age,
                free,
            };
            let p = plan::plan(&input);
            let mut again = false;
            for &(k, _) in &p.delete {
                if !std::mem::replace(&mut c.tried[k], true) {
                    match scan::claim_day(&list.files[k]) {
                        Some(cl) => c.claims.push(cl),
                        None => (c.days[k].claimed, again) = (true, true),
                    }
                }
            }
            if !again {
                return p;
            }
        }
    }

    /// Crash order (ADR 0013 D3 guard 3): the state file gets the capped days and the list of
    /// the age days before they are unlinked. `false`: it cannot be written, so no age day may go.
    fn reserve(&self, plan: &plan::Plan, days: &[plan::Day], s: &mut Saved, capped: bool) -> bool {
        let ages: Vec<(String, NaiveDate)> =
            plan.delete.iter().filter(|(_, r)| *r == RetentionRule::Age).map(|&(k, _)| (days[k].session.clone(), days[k].day)).collect();
        if ages.is_empty() {
            return true;
        }
        let mut next = s.clone();
        if capped {
            clock_state::note_capped(&mut next, ages.len());
        }
        next.reserved = ages;
        match state_file::write(&self.data_dir, &next) {
            Ok(()) => {
                *s = next;
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, "retention: cannot reserve age days; none is deleted by age in this pass");
                false
            }
        }
    }
}

/// One hourly pass. With a queue, the age days of `stable` are always left to the age job (ADR 0013
/// D3 guard 4), also while one waits on the queue; a second job is not put on it.
fn hourly_pass(engine: &Arc<Mutex<Engine>>, job: AgeJob) -> Option<RetentionEvent> {
    let (ev, wanted) = engine.lock().unwrap_or_else(|e| e.into_inner()).pass_with(job.queue.is_some());
    if wanted {
        job.submit(engine.clone());
    }
    ev
}

/// The age job of `stable` on the serial low-priority queue: one full pass with the age days
/// allowed, at most `AGE_BATCH_DAYS` of them; one job at a time.
struct AgeJob {
    queue: Option<HeavySubmit>,
    tx: mpsc::Sender<Option<RetentionEvent>>,
    pending: Arc<std::sync::atomic::AtomicBool>,
}

impl AgeJob {
    fn submit(self, engine: Arc<Mutex<Engine>>) {
        use std::sync::atomic::Ordering;
        let Some(queue) = self.queue else { return };
        if self.pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let (tx, pending) = (self.tx, self.pending.clone());
        let ok = queue(Box::new(move || {
            let ev = engine.lock().unwrap_or_else(|e| e.into_inner()).pass_with(false).0;
            pending.store(false, Ordering::Release);
            let _ = tx.send(ev);
        }));
        if !ok {
            self.pending.store(false, Ordering::Release);
        }
    }
}

/// The days of one pass with the claims taken so far; the claims hold until the unlinks end.
struct Claimed {
    days: Vec<plan::Day>,
    tried: Vec<bool>,
    claims: Vec<Vec<crate::claim::Claim>>,
}

fn unlink(d: &plan::Day, files: &[PathBuf], rule: RetentionRule) -> RetentionDeletion {
    let bytes = scan::unlink_day(files);
    tracing::info!(session = %crate::session_id::stamp_of(&d.session), day = %d.day, bytes, rule = ?rule, "retention: deleted day");
    RetentionDeletion { session: d.session.clone(), day: d.day, rule, bytes, bundle: false }
}

#[cfg(test)]
mod log_tests;
#[cfg(test)]
#[path = "pass_tests.rs"]
mod pass_tests;
