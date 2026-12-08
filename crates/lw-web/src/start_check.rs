//! The start check in the web layer (task 0419, docs/design/first-run.md §2.4, §3): the types of
//! `StatusResponse.first_run`, the feed that the binary gives, the card rule and the route
//! `POST /api/start-check`. The check and its rules are in lw-check, which this crate does not
//! import: the binary runs the check and converts the result into these types.

use chrono::{DateTime, Utc};
use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// State of the newest run of the start check.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum StartCheckPhase {
    Running,
    Done,
    TimedOut,
}

/// The readiness level of `check` (docs/ADVISOR.md).
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum CheckLevel {
    Go,
    GoWithCaveats,
    NoGo,
}

/// The level of a check line that has something to repair.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum LineLevel {
    Warn,
    Fail,
}

/// One finished run of the start check.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StartCheck {
    pub level: CheckLevel,
    pub at: DateTime<Utc>,
    pub items: Vec<StartCheckItem>,
    pub lines: Vec<StartCheckLine>,
}

/// One readiness item: what spoils which conclusion. The first one is the top action.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StartCheckItem {
    pub code: String,
    pub spoils: String,
    pub evidence: String,
    pub fix: String,
    pub blocking: bool,
}

/// One `WARN` or `FAIL` line of the check, as `linkwatch check` prints it.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StartCheckLine {
    #[cfg_attr(feature = "ts", ts(inline))]
    pub level: LineLevel,
    pub name: String,
    pub detail: String,
    pub fix: Option<String>,
}

/// The start check card of the web UI (`StatusResponse.first_run`).
#[derive(Serialize, Clone, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FirstRun {
    pub phase: StartCheckPhase,
    pub check: Option<StartCheck>,
    pub baseline_at: DateTime<Utc>,
    pub baseline_ready: bool,
    pub can_recheck: bool,
}

/// What the binary publishes about the start check. `check` is the newest finished result; it
/// stays while a new run goes on.
#[derive(Clone, Debug)]
pub struct CheckRun {
    pub phase: StartCheckPhase,
    pub check: Option<StartCheck>,
}

/// Starts a new run in the background and publishes [`StartCheckPhase::Running`] before it
/// returns. False when a run still goes on.
pub type Recheck = Arc<dyn Fn() -> bool + Send + Sync>;

/// The start check of the process, as the binary gives it to the server.
#[derive(Clone)]
pub struct StartCheckFeed {
    state: watch::Receiver<CheckRun>,
    recheck: Recheck,
    /// The service start. Monotonic: a clock that NTP corrects after a boot moves no limit.
    since: Instant,
}

impl StartCheckFeed {
    pub fn new(state: watch::Receiver<CheckRun>, recheck: Recheck) -> Self {
        Self { state, recheck, since: Instant::now() }
    }
}

/// The card `up` after the service start, or None when it is over (spec §2.4).
pub(crate) fn first_run(_run: &CheckRun, _up: Duration, _now: DateTime<Utc>, _can_recheck: bool) -> Option<FirstRun> {
    None
}
