//! The start check of the running service (task 0419, docs/design/first-run.md §2): it runs
//! `check_at_start` beside the measurement, writes the result to the journal and publishes it for
//! the web UI. The measurement never waits for it and never stops for it. The rules are those of
//! `check` and its readiness advisor; this file holds none.

mod recheck;

use lw_check::readiness::{self, Readiness, ReadyLevel};
use lw_check::{self as check, Item, Level};
use lw_config::Config;
use lw_model::{StartReadiness, alias_mac_names};
use lw_store::session_id::journal_error;
use lw_web as web;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tracing::{info, warn};

/// One run of the check. The service gives `check_at_start`; tests give a fake. The future runs on
/// the thread that makes it.
pub(crate) type CheckFn = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Vec<Item>>>> + Send + Sync>;

/// The start check of one process: one run at a time.
#[derive(Clone)]
pub(crate) struct Runner {
    cfg: Arc<Config>,
    check: CheckFn,
    limit: Duration,
    state: Arc<watch::Sender<web::CheckRun>>,
    /// The readiness level of the newest finished run, for the run (task 0461).
    level: Arc<watch::Sender<Option<StartReadiness>>>,
}

impl Runner {
    pub(crate) fn new(cfg: &Config, check: CheckFn, limit: Duration) -> Self {
        let state = watch::Sender::new(web::CheckRun { phase: web::StartCheckPhase::Running, check: None, busy: false });
        Self { cfg: Arc::new(cfg.clone()), check, limit, state: Arc::new(state), level: Arc::new(watch::Sender::new(None)) }
    }

    /// Starts one run in the background. False while a run goes on.
    pub(crate) fn start(&self) -> bool {
        self.launch().is_some()
    }

    /// The task of a new run says what [`Runner::publish`] gives. None while a run goes on.
    fn launch(&self) -> Option<JoinHandle<Published>> {
        let claimed = self.state.send_if_modified(|r| {
            let free = !r.busy;
            if free {
                (r.phase, r.busy) = (web::StartCheckPhase::Running, true);
            }
            free
        });
        if !claimed {
            return None;
        }
        let (tx, rx) = oneshot::channel();
        let (check, limit, free) = (self.check.clone(), self.limit, Free(self.state.clone()));
        // A thread with its own runtime: `check` reads files and asks sockets in blocking calls,
        // which must not hold a worker of the monitor. A check that hangs stays on this thread.
        let thread = std::thread::Builder::new().name("start-check".into()).spawn(move || {
            let items = run_here(&check, limit);
            drop(free);
            let _ = tx.send(items);
        });
        if let Err(e) = thread {
            warn!("start check: cannot start a thread: {e}");
        }
        Some(tokio::spawn(self.clone().publish(rx)))
    }

    /// Waits for the thread, at most the time limit, then logs and publishes what it found.
    async fn publish(self, found: oneshot::Receiver<Option<Vec<Item>>>) -> Published {
        let items = tokio::time::timeout(self.limit, found).await.ok().and_then(Result::ok).flatten();
        let Some(items) = items else {
            warn!("start check: did not finish in {} s; run `linkwatch check` on the device", self.limit.as_secs());
            self.state.send_modify(|r| r.phase = web::StartCheckPhase::TimedOut);
            return Published::default();
        };
        let ready = readiness::assess(&items, &self.cfg);
        journal(&items, &ready, &self.cfg.data_dir);
        let level = start_level(ready.level);
        self.level.send_replace(Some(level));
        let check = Some(web_check(&items, &ready));
        self.state.send_modify(|r| (r.phase, r.check) = (web::StartCheckPhase::Done, check));
        Published { may_come_up: check::path_may_come_up(&items), level: Some(level) }
    }

    /// What the run gets (`RunOpts::readiness`, task 0461): the level of each finished run.
    pub(crate) fn readiness(&self) -> lw_run::ReadinessFeed {
        self.level.subscribe()
    }

    /// What the run gets for a session that a network change opens (`RunOpts::new_check`, task
    /// 0481 f2): a run of its own, started after the run that goes on now (that one began on the
    /// network before), and its level. `None`: the run did not end within the limit.
    pub(crate) fn new_check(&self) -> lw_run::NewCheck {
        let runner = self.clone();
        lw_run::NewCheck::new(move || Box::pin(runner.clone().own_run()))
    }

    /// One run that this call starts, and its level: the one its own task gives, never the shared
    /// feed (a run before can write there late, r1 f3).
    async fn own_run(self) -> Option<StartReadiness> {
        let mut state = self.state.subscribe();
        loop {
            if let Some(run) = self.launch() {
                return run.await.ok()?.level;
            }
            state.wait_for(|r| !r.busy).await.ok()?;
        }
    }

    /// What the web server gets: the results, and the way to start a new run.
    pub(crate) fn feed(&self) -> web::StartCheckFeed {
        let runner = self.clone();
        web::StartCheckFeed::new(self.state.subscribe(), Arc::new(move || runner.start()))
    }
}

/// What one run gave. Default: it did not end within the limit.
#[derive(Debug, Default, Clone, Copy)]
struct Published {
    /// A path failed that can still come up (task 0449).
    may_come_up: bool,
    /// The readiness level; None for a run that timed out.
    level: Option<StartReadiness>,
}

/// Marks the thread of a run as ended, also when the check panics.
struct Free(Arc<watch::Sender<web::CheckRun>>);

impl Drop for Free {
    fn drop(&mut self) {
        self.0.send_modify(|r| r.busy = false);
    }
}

/// Runs the check on this thread. None: no runtime, or the check did not end within `limit`.
fn run_here(check: &CheckFn, limit: Duration) -> Option<Vec<Item>> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    runtime.block_on(async { tokio::time::timeout(limit, check()).await.ok() })
}

/// What the start check of the service gives: the feed of the web server, and the level of each
/// finished run for the run (`RunOpts::readiness`, task 0461).
pub(crate) struct Started {
    pub(crate) web: web::StartCheckFeed,
    pub(crate) readiness: lw_run::ReadinessFeed,
    /// A run of its own for a session that a network change opens (task 0481 f2).
    pub(crate) new_check: lw_run::NewCheck,
}

/// Starts the check of the service. `linkwatch run` calls it before the monitor.
pub(crate) fn spawn(cfg: &Config) -> Started {
    let own = Arc::new(cfg.clone());
    let check: CheckFn = Arc::new(move || {
        let cfg = own.clone();
        Box::pin(async move { check::check_at_start(&cfg).await })
    });
    let runner = Runner::new(cfg, check, Duration::from_secs(web::limits::START_CHECK_TIMEOUT_S));
    runner.start_first(tokio::time::sleep);
    Started { web: runner.feed(), readiness: runner.readiness(), new_check: runner.new_check() }
}

/// The record of a result, also for a host without the web UI: the summary line, then every `FAIL`
/// line of the check. Those hold every blocking item and the lines without a readiness code, such
/// as a bad token file. The texts of the check are for its owner; the journal goes into bug reports,
/// so a line has no data dir and no interface name made from a MAC (task 0556).
fn journal(items: &[Item], ready: &Readiness, data_dir: &Path) {
    let shown = |text: String| alias_mac_names(&journal_error(&data_dir.join(lw_store::META_FILE), &text)).into_owned();
    info!("{}", shown(summary_line(ready)));
    for i in items.iter().filter(|i| i.level == Level::Fail) {
        let fix = i.fix.as_ref().map(|f| format!("; fix: {f}")).unwrap_or_default();
        warn!("{}", shown(format!("start check: FAIL {}: {}{fix}", i.name, i.detail)));
    }
}

/// The first journal line of a result.
fn summary_line(ready: &Readiness) -> String {
    let word = match ready.level {
        ReadyLevel::Go => "GO",
        ReadyLevel::GoWithCaveats => "GO WITH CAVEATS",
        ReadyLevel::NoGo => "NO-GO",
    };
    let top = ready.top.as_ref().map(|t| format!("; top action: {}", t.fix)).unwrap_or_default();
    format!("start check: {word}{top}")
}

/// The level that the run records (`EventKind::Readiness`); the advisor decides it.
fn start_level(level: ReadyLevel) -> StartReadiness {
    match level {
        ReadyLevel::Go => StartReadiness::Go,
        ReadyLevel::GoWithCaveats => StartReadiness::GoWithCaveats,
        ReadyLevel::NoGo => StartReadiness::NoGo,
    }
}

/// The result of `check` and the advisor in the types of the web API.
fn web_check(items: &[Item], ready: &Readiness) -> web::StartCheck {
    let level = match ready.level {
        ReadyLevel::Go => web::CheckLevel::Go,
        ReadyLevel::GoWithCaveats => web::CheckLevel::GoWithCaveats,
        ReadyLevel::NoGo => web::CheckLevel::NoGo,
    };
    let advice = ready.top.iter().chain(&ready.items).map(|i| web::StartCheckItem {
        code: i.code.into(),
        spoils: i.spoils.into(),
        evidence: i.evidence.clone(),
        fix: i.fix.clone(),
        blocking: i.blocking,
    });
    web::StartCheck { level, at: chrono::Utc::now(), items: advice.collect(), lines: items.iter().filter_map(web_line).collect() }
}

/// A check line with something to repair; None for `ok` and `info`.
fn web_line(i: &Item) -> Option<web::StartCheckLine> {
    let level = match i.level {
        Level::Warn => web::LineLevel::Warn,
        Level::Fail => web::LineLevel::Fail,
        Level::Ok | Level::Info => return None,
    };
    Some(web::StartCheckLine { level, name: i.name.clone(), detail: i.detail.clone(), fix: i.fix.clone() })
}

#[cfg(test)]
mod tests;
