//! The start check in the web layer (task 0419, docs/design/first-run.md §2.4, §3): the types of
//! `StatusResponse.first_run`, the feed that the binary gives, the card rule and the route
//! `POST /api/start-check`. The check and its rules are in lw-check, which this crate does not
//! import: the binary runs the check and converts the result into these types.

use crate::api::ErrorResponse;
use crate::token::Access;
use crate::{AppState, limits};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use std::sync::{Arc, Mutex, PoisonError};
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
    /// A thread still runs the check, also after the time limit, when it hangs.
    pub busy: bool,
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
    /// The service start on the wall clock, as the status shows it.
    started: Arc<Mutex<DateTime<Utc>>>,
}

impl StartCheckFeed {
    pub fn new(state: watch::Receiver<CheckRun>, recheck: Recheck) -> Self {
        Self { state, recheck, since: Instant::now(), started: Arc::new(Mutex::new(Utc::now())) }
    }

    /// The wall time of the service start, `up` ago. The same value on every request, so that the UI
    /// can tell one start from the next; it moves only when the clock was set meanwhile.
    pub(crate) fn started(&self, now: DateTime<Utc>, up: Duration) -> DateTime<Utc> {
        let seen = now - TimeDelta::from_std(up).unwrap_or_default();
        let mut kept = self.started.lock().unwrap_or_else(PoisonError::into_inner);
        if (seen - *kept).abs() > TimeDelta::seconds(limits::CLOCK_SET_S) {
            *kept = seen;
        }
        *kept
    }
}

/// The card `up` after the service start at `started`, or None when it is over (spec §2.4).
pub(crate) fn first_run(run: &CheckRun, up: Duration, started: DateTime<Utc>, can_recheck: bool) -> Option<FirstRun> {
    let blocked = run.check.as_ref().is_some_and(|c| c.level == CheckLevel::NoGo);
    if !blocked && up >= Duration::from_secs(limits::FIRST_RUN_CARD_S) {
        return None;
    }
    let baseline = Duration::from_secs(limits::FIRST_RUN_BASELINE_S);
    Some(FirstRun {
        phase: run.phase,
        check: run.check.clone(),
        baseline_at: started + TimeDelta::from_std(baseline).unwrap_or_default(),
        baseline_ready: up >= baseline,
        can_recheck: can_recheck && !run.busy,
    })
}

impl AppState {
    /// The card of one status answer. `can_recheck` is true for the owner only, while no run is alive.
    pub(crate) fn first_run(&self, authed: bool) -> Option<FirstRun> {
        let feed = self.start_check.as_ref()?;
        let owner = authed && matches!(self.tokens.access(), Access::Token(_));
        let run = feed.state.borrow().clone();
        let up = feed.since.elapsed();
        first_run(&run, up, feed.started(Utc::now(), up), owner)
    }
}

/// Body of the 202 answer of [`post`].
#[derive(Serialize)]
struct Started {
    phase: StartCheckPhase,
}

fn refused(code: StatusCode, why: &str) -> Response {
    (code, Json(ErrorResponse { error: why.into() })).into_response()
}

const RUNNING: &str = "a check is running";
/// The card shows `timed_out` and the same command (spec §4).
const HUNG: &str = "the last check did not end and still runs; run \
                    `sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check` on the device";

/// Why no new run can start now, if so.
fn occupied(run: &CheckRun) -> Option<&'static str> {
    match run.phase {
        StartCheckPhase::Running => Some(RUNNING),
        _ => run.busy.then_some(HUNG),
    }
}

/// `POST /api/start-check`: a new run of the start check. Owner only, one run at a time, one start
/// per [`limits::START_CHECK_MIN_GAP_S`].
pub(crate) async fn post(State(st): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(r) = crate::api::owner_post(&st, &headers) {
        return r;
    }
    let Some(feed) = &st.start_check else {
        return refused(StatusCode::SERVICE_UNAVAILABLE, "the start check is not available in this process");
    };
    // Before the rate limit: a request that starts nothing takes no slot.
    if let Some(why) = occupied(&feed.state.borrow()) {
        return refused(StatusCode::CONFLICT, why);
    }
    let gap = Duration::from_secs(limits::START_CHECK_MIN_GAP_S);
    if let Some(r) = crate::api::rate_limit(&st.last_check, gap, "check") {
        return r;
    }
    if !(feed.recheck)() {
        return refused(StatusCode::CONFLICT, RUNNING);
    }
    (StatusCode::ACCEPTED, Json(Started { phase: StartCheckPhase::Running })).into_response()
}
