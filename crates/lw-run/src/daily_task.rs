//! The scheduler of the daily summaries (ADR 0013 D6 rule 2). It decides when a day is built; the
//! build itself (`lw_session::daily::build_and_write`) runs only as one job of the heavy queue
//! (D5 rule 8), never on this task and never on the tick task. One job at a time.
//!
//! - Regular: the day that just ended, `DAILY_SUMMARY_DELAY` after its end, when the process was
//!   running then.
//! - Catch-up (days with day files and no summary, or an older `v`): never at open. It starts
//!   `CATCHUP_START_DELAY` after the start of the session, then one day per `CATCHUP_EVERY`,
//!   newest day first.
//! - No day is built before its end plus `DAILY_SUMMARY_DELAY` (its last lines are on disk), so
//!   today and a day after a clock step back are never built.
//! - A failed build is tried again at the next slot, at most `DAILY_BUILD_TRIES` times in one
//!   session; a day with no data is not tried again (no error loop). A restart tries again.

use super::*;
use crate::clock::mono_ns;
use chrono::{DateTime, NaiveDate, Utc};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

mod limits {
    use chrono::TimeDelta;

    /// After a UTC day ends, its last lines reach the disk (ADR 0013 D6 rule 2).
    pub(super) const DAILY_SUMMARY_DELAY: TimeDelta = TimeDelta::minutes(10);
    /// Catch-up waits after the start, so a start does not load the host (D6 rule 2).
    pub(super) const CATCHUP_START_DELAY: TimeDelta = TimeDelta::minutes(10);
    /// One catch-up day per this time: 30 days take about 2.5 h, one short job at a time.
    pub(super) const CATCHUP_EVERY: TimeDelta = TimeDelta::minutes(5);
    /// With nothing to catch up, the next look at the summary files is this much later.
    pub(super) const IDLE_LOOK: TimeDelta = TimeDelta::hours(1);
    /// Tries of one day in one session: a day that fails again and again (a broken file that
    /// the reader cannot skip) must not fill the log or the queue.
    pub(super) const DAILY_BUILD_TRIES: u32 = 3;
    /// How often the task wakes up to look at the clock.
    pub(super) const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(60);
}
use limits::*;

/// One day of one session.
pub type DayJob = (PathBuf, NaiveDate);

/// When to build which day: the rules of the module doc on a given clock (tests use a fake one).
pub(crate) struct Plan {
    started: DateTime<Utc>,
    /// The time of the last catch-up slot.
    last_catchup: Option<DateTime<Utc>>,
    /// No catch-up look before this time (nothing was missing).
    idle_until: Option<DateTime<Utc>>,
    /// The day whose regular build was looked for.
    regular_seen: Option<NaiveDate>,
    tries: HashMap<DayJob, u32>,
}

fn midnight(d: NaiveDate) -> DateTime<Utc> {
    d.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc()
}

impl Plan {
    pub(crate) fn new(started: DateTime<Utc>) -> Self {
        Self { started, last_catchup: None, idle_until: None, regular_seen: None, tries: HashMap::new() }
    }

    /// Whether [`Plan::next`] may give a day at `now`: the caller reads the summary files only then.
    pub(crate) fn may_run(&self, now: DateTime<Utc>) -> bool {
        self.regular_due(now) || self.catchup_due(now)
    }

    fn regular_due(&self, now: DateTime<Utc>) -> bool {
        let at = midnight(now.date_naive()) + DAILY_SUMMARY_DELAY;
        now >= at && self.started < at && self.regular_seen != Some(now.date_naive())
    }

    fn catchup_due(&self, now: DateTime<Utc>) -> bool {
        now >= self.started + CATCHUP_START_DELAY
            && self.last_catchup.is_none_or(|t| now >= t + CATCHUP_EVERY || now < t)
            && self.idle_until.is_none_or(|t| now >= t || now + IDLE_LOOK < t)
    }

    /// The day to build at `now`, from `missing` (newest day first); `None` when no slot is open.
    pub(crate) fn next(&mut self, now: DateTime<Utc>, missing: &[DayJob]) -> Option<DayJob> {
        let ready = |j: &&DayJob| {
            midnight(j.1) + chrono::TimeDelta::days(1) + DAILY_SUMMARY_DELAY <= now
                && self.tries.get(*j).is_none_or(|n| *n < DAILY_BUILD_TRIES)
        };
        let todo: Vec<&DayJob> = missing.iter().filter(ready).collect();
        if self.regular_due(now) {
            self.regular_seen = Some(now.date_naive());
            let yesterday = now.date_naive().pred_opt();
            if let Some(j) = todo.iter().find(|j| Some(j.1) == yesterday) {
                return Some((*j).clone());
            }
        }
        if !self.catchup_due(now) {
            return None;
        }
        let Some(j) = todo.first() else {
            self.idle_until = Some(now + IDLE_LOOK);
            return None;
        };
        self.last_catchup = Some(now);
        Some((*j).clone())
    }

    /// The build of `job` failed: it counts as a try.
    pub(crate) fn failed(&mut self, job: &DayJob) {
        *self.tries.entry(job.clone()).or_default() += 1;
    }

    /// The day has no data: it is not tried again in this session.
    pub(crate) fn empty(&mut self, job: &DayJob) {
        self.tries.insert(job.clone(), DAILY_BUILD_TRIES);
    }
}

type Done = tokio::sync::oneshot::Receiver<anyhow::Result<bool>>;

/// The two functions of the session service that the scheduler calls (`lw_session::daily`). lw-run
/// does not import lw-session (docs/ARCHITECTURE.md §3.0), so the binary installs them, as it
/// gives the session loader to the web.
#[derive(Clone, Copy)]
pub struct DailyBuilder {
    /// `lw_session::daily::missing`: the days to build, newest first.
    pub missing: fn(&Path, NaiveDate) -> Vec<DayJob>,
    /// `lw_session::daily::build_and_write`: `false` when the day has no data.
    pub build: fn(&Path, NaiveDate) -> anyhow::Result<bool>,
}

static BUILDER: OnceLock<DailyBuilder> = OnceLock::new();

/// The evidence step of the summary job (ADR 0018 D2 rules 2 and 4, `lw_session::evidence::report_part`):
/// a written summary fills the report parts of its day and names the `report` triggers.
#[derive(Clone, Copy)]
pub struct EvidenceHook {
    /// The late days to summarize once more (match days of `not_made` entries), any order.
    pub late: fn(&Path, NaiveDate) -> Vec<DayJob>,
    /// After the summary of the day: the `report` triggers. `open`: the open incident onset of
    /// the live session, `None` for another session.
    pub after: AfterSummary,
}

/// `lw_session::evidence::report_part::after_summary`.
pub type AfterSummary = fn(&Path, NaiveDate, Option<DateTime<Utc>>) -> std::io::Result<Vec<lw_store::evidence::Trigger>>;

static HOOK: OnceLock<EvidenceHook> = OnceLock::new();

/// Makes `h` the evidence step of this process (the first call wins). Without it the summary job
/// makes no report part and no `report` trigger.
pub fn install_evidence_hook(h: EvidenceHook) {
    let _ = HOOK.set(h);
}

/// The days to build: the missing summaries and the late days, newest first, each once.
fn todo(builder: DailyBuilder, data_dir: &Path, today: NaiveDate) -> Vec<DayJob> {
    let mut all = (builder.missing)(data_dir, today);
    if let Some(h) = HOOK.get() {
        all.extend((h.late)(data_dir, today));
    }
    all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    all.dedup();
    all
}

/// Makes `b` the daily builder of this process (the first call wins). Without it, no daily
/// summary is built.
pub fn install_daily_builder(b: DailyBuilder) {
    let _ = BUILDER.set(b);
}

/// The task: looks once a minute, and puts at most one build on the heavy queue at a time.
pub(super) async fn daily_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    let Some(builder) = BUILDER.get().copied() else {
        warn!("daily summaries: no builder installed; no summary is built in this session");
        return wait_for_stop(&mut rx).await;
    };
    let queue = match crate::heavy_queue::shared() {
        Ok(q) => q,
        Err(e) => {
            warn!("daily summaries: no heavy queue ({e}); no summary is built in this session");
            return wait_for_stop(&mut rx).await;
        }
    };
    let up = Duration::from_nanos(mono_ns().saturating_sub(ctx.started_mono));
    let mut plan = Plan::new(Utc::now() - chrono::TimeDelta::from_std(up).unwrap_or_default());
    let mut pending: Option<(DayJob, Done)> = None;
    loop {
        if let Some((job, done)) = pending.as_mut() {
            match done.try_recv() {
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {}
                Ok(Ok(true)) => pending = None,
                Ok(Ok(false)) => {
                    plan.empty(job);
                    pending = None;
                }
                Ok(Err(e)) => {
                    warn!(day = %job.1, "daily summary failed: {e:#}");
                    plan.failed(job);
                    pending = None;
                }
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                    plan.failed(job);
                    pending = None;
                }
            }
        }
        let now = Utc::now();
        if pending.is_none() && plan.may_run(now) {
            let dir = ctx.cfg.data_dir.clone();
            let missing = tokio::task::spawn_blocking(move || todo(builder, &dir, now.date_naive())).await.unwrap_or_default();
            if let Some(job) = plan.next(now, &missing) {
                let live = LiveDir { dir: live_dir(&ctx), store: ctx.store.clone() };
                pending = submit(&queue, builder, live, &job, &mut plan).map(|done| (job, done));
            }
        }
        if sleep_or_stop(&mut rx, LOOK_EVERY).await {
            return Ok(());
        }
    }
}

/// Waits for the stop of the session. A task that ends before it counts as stopped for
/// `supervise`, which restarts it and writes a `TaskRestart` event each time (review 0454 f1).
async fn wait_for_stop(rx: &mut watch::Receiver<bool>) -> anyhow::Result<()> {
    while !sleep_or_stop(rx, LOOK_EVERY).await {}
    Ok(())
}

/// The live session: its dir and the store that takes its bundle triggers.
struct LiveDir {
    dir: Option<PathBuf>,
    store: Arc<store::StoreHandle>,
}

fn live_dir(ctx: &Ctx) -> Option<PathBuf> {
    ctx.live.read(|s| s.session.as_ref().map(|m| ctx.cfg.data_dir.join(&m.session)))
}

/// Puts the build of `job` on the heavy queue; then the evidence step of the day.
fn submit(queue: &crate::heavy_queue::HeavyQueue, builder: DailyBuilder, live: LiveDir, job: &DayJob, plan: &mut Plan) -> Option<Done> {
    let (tx, done) = tokio::sync::oneshot::channel();
    let (dir, day) = job.clone();
    if queue.submit(Box::new(move || {
        let r = (builder.build)(&dir, day).and_then(|built| evidence_step(built, &dir, day, &live).map(|()| built));
        if matches!(r, Ok(true)) {
            crate::escalate_input::summary_written(); // new incidents for the escalation rule
        }
        let _ = tx.send(r);
    })) {
        Some(done)
    } else {
        plan.failed(job);
        None
    }
}

/// The report parts of a built day, and its `report` triggers to the store of the live session
/// (a trigger only sends; the store writes later). A failed step fails the job: it counts as a
/// try, so a broken index does not loop.
fn evidence_step(built: bool, dir: &Path, day: NaiveDate, live: &LiveDir) -> anyhow::Result<()> {
    let Some(h) = HOOK.get().filter(|_| built) else { return Ok(()) };
    let is_live = live.dir.as_deref() == Some(dir);
    let triggers = (h.after)(dir, day, if is_live { live.store.open_incident() } else { None })?;
    if is_live {
        for t in triggers {
            live.store.evidence(t);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/daily_task.rs"]
mod tests;
