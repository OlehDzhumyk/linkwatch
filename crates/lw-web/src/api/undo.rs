//! A new measurement at home without a question (task 0573, docs/design/home-mode.md §8 item 7): the switch
//! waits [`UNDO_WAIT`] in the service, and each owner can cancel it. State table: the task file
//! `tasks/0573-undo-in-place-of-the-dialog-at-home.md`.
//!
//! [`Switches`] holds the one switch that waits and the time of the last start, under one lock: a cancel and
//! the end of the wait have one winner, and two requests cannot both get a place. An end stays for
//! [`UNDO_RESULT_KEEP`], so that a page that was closed can show it. A restart of the service drops all.

use super::ApiError;
use super::auth::{control_off, too_many, wait_left};
use super::control::{SWITCH_MIN_INTERVAL, start};
use crate::caller::{Caller, still_in};
use crate::control::{ControlHandle, SessionRequest};
use crate::everyone::owner_now;
use crate::home_network::HomeState;
use crate::home_state::request_state;
use crate::limits::{UNDO_RESULT_KEEP, UNDO_WAIT};
use crate::{AppState, Peer, Role};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

/// In `GET /api/control`, for an owner only: whether this browser gets the undo, and the last switch with one.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct UndoResponse {
    /// The service sees this browser in the home network, so a new measurement needs no question.
    pub available: bool,
    /// The switch that waits or starts, or how the last one ended (for 1 h, until the next switch).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub switch: Option<UndoSwitch>,
}

/// One switch with an undo. Also the answer of the request that made it, and of its cancel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct UndoSwitch {
    /// The name of this switch for a cancel. Random: an id from before a restart fits nothing.
    pub id: u32,
    pub point: Option<String>,
    pub state: UndoState,
    /// With `waits`: the time until the start, in ms. Not a time of day: the clock of a browser can be wrong.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub left_ms: Option<u32>,
    /// With `failed`: why.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub error: Option<String>,
}

/// Where a switch with an undo is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) enum UndoState {
    /// The time for a cancel runs.
    Waits,
    /// The run loop has it: too late for a cancel.
    Starts,
    Started,
    Cancelled,
    /// Nothing started: the browser that asked has no access any more.
    NoAccess,
    /// Nothing started: the browser that asked is not in the home network any more.
    NotHome,
    /// The start failed.
    Failed,
    /// No answer of the run loop in time. It has the switch and can still start it.
    Unknown,
}

/// Why a switch gets no place.
pub(crate) enum NoPlace {
    /// Another one waits or starts.
    Busy,
    /// The last start was not long ago: wait this time.
    TooSoon(Duration),
}

impl IntoResponse for NoPlace {
    fn into_response(self) -> Response {
        match self {
            Self::Busy => ApiError(StatusCode::CONFLICT, "another switch is in progress".into()).into_response(),
            Self::TooSoon(left) => too_many(left, "switch"),
        }
    }
}

enum Phase {
    Waits {
        ends: Instant,
        /// Dropped or used: the task of the wait ends.
        _cancel: oneshot::Sender<()>,
    },
    Starts,
    End {
        state: UndoState,
        error: Option<String>,
        at: Instant,
    },
}

struct Entry {
    id: u32,
    point: Option<String>,
    phase: Phase,
}

impl Entry {
    fn view(&self) -> UndoSwitch {
        let (state, left_ms, error) = match &self.phase {
            Phase::Waits { ends, .. } => {
                let left = ends.saturating_duration_since(Instant::now()).as_millis();
                (UndoState::Waits, Some(u32::try_from(left).unwrap_or(u32::MAX)), None)
            }
            Phase::Starts => (UndoState::Starts, None, None),
            Phase::End { state, error, .. } => (*state, None, error.clone()),
        };
        UndoSwitch { id: self.id, point: self.point.clone(), state, left_ms, error }
    }
}

#[derive(Default)]
struct Slot {
    /// The time of the last switch that went to the run loop (rate limit).
    last: Option<Instant>,
    entry: Option<Entry>,
}

impl Slot {
    /// No switch waits or starts, and the last start is long enough ago.
    fn free(&self) -> Result<(), NoPlace> {
        if self.entry.as_ref().is_some_and(|e| !matches!(e.phase, Phase::End { .. })) {
            return Err(NoPlace::Busy);
        }
        self.last.and_then(|t| wait_left(t.elapsed(), SWITCH_MIN_INTERVAL)).map_or(Ok(()), |left| Err(NoPlace::TooSoon(left)))
    }

    /// The switch `id`, when it still waits.
    fn waits(&mut self, id: u32) -> Option<&mut Entry> {
        self.entry.as_mut().filter(|e| e.id == id && matches!(e.phase, Phase::Waits { .. }))
    }
}

/// The place of a switch that waits.
struct Place {
    view: UndoSwitch,
    ends: Instant,
    /// Completes at a cancel.
    cancelled: oneshot::Receiver<()>,
}

/// The session switches of the web: the limit between two of them, and the one with an undo.
#[derive(Default)]
pub(crate) struct Switches {
    slot: Mutex<Slot>,
    /// Marked at each change of the entry: an open live stream of an owner says so.
    changed: watch::Sender<()>,
}

impl Switches {
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A place for a switch without an undo, which starts now. The end of an older one is old news then.
    pub(crate) fn take(&self) -> Result<(), NoPlace> {
        let mut slot = self.lock();
        slot.free()?;
        slot.last = Some(Instant::now());
        if slot.entry.take().is_some() {
            self.changed.send_replace(());
        }
        Ok(())
    }

    /// A place for a switch that waits. It does not use the limit yet:
    /// a cancelled switch makes no session.
    fn wait(&self, id: u32, point: Option<String>) -> Result<Place, NoPlace> {
        let mut slot = self.lock();
        slot.free()?;
        let (tx, cancelled) = oneshot::channel();
        let ends = Instant::now() + UNDO_WAIT;
        let entry = Entry { id, point, phase: Phase::Waits { ends, _cancel: tx } };
        let view = entry.view();
        slot.entry = Some(entry);
        self.changed.send_replace(());
        Ok(Place { view, ends, cancelled })
    }

    /// The end of the wait: from now no cancel, and the limit counts. False: a cancel was first.
    fn begin(&self, id: u32) -> bool {
        let mut slot = self.lock();
        let Some(entry) = slot.waits(id) else { return false };
        entry.phase = Phase::Starts;
        slot.last = Some(Instant::now());
        self.changed.send_replace(());
        true
    }

    /// The rule does not hold at the end of the wait. Nothing started, so the limit does not count.
    fn refuse(&self, id: u32, why: UndoState) {
        let mut slot = self.lock();
        if let Some(entry) = slot.waits(id) {
            entry.phase = Phase::End { state: why, error: None, at: Instant::now() };
            self.changed.send_replace(());
        }
    }

    /// The result of the run loop.
    fn end(&self, id: u32, state: UndoState, error: Option<String>) {
        let mut slot = self.lock();
        if let Some(entry) = slot.entry.as_mut().filter(|e| e.id == id) {
            entry.phase = Phase::End { state, error, at: Instant::now() };
            self.changed.send_replace(());
        }
    }

    /// Cancels the switch `id`. A second cancel of it gets the same answer. Err: it does not wait.
    pub(super) fn cancel(&self, id: u32) -> Result<UndoSwitch, &'static str> {
        let mut slot = self.lock();
        if let Some(entry) = slot.waits(id) {
            entry.phase = Phase::End { state: UndoState::Cancelled, error: None, at: Instant::now() };
            self.changed.send_replace(());
        }
        match slot.entry.as_ref().filter(|e| e.id == id).map(Entry::view) {
            Some(s) if s.state == UndoState::Cancelled => Ok(s),
            Some(s) if matches!(s.state, UndoState::Starts | UndoState::Started) => Err("the new measurement has already started"),
            _ => Err("this switch does not wait any more"),
        }
    }

    /// Frees the place of a switch whose task ended before its result: the service stops.
    fn forget(&self, id: u32) {
        let mut slot = self.lock();
        if slot.entry.as_ref().is_some_and(|e| e.id == id && !matches!(e.phase, Phase::End { .. })) {
            slot.entry = None;
            self.changed.send_replace(());
        }
    }

    /// The switch of now, or how the last one ended.
    pub(crate) fn view(&self) -> Option<UndoSwitch> {
        let slot = self.lock();
        let old = |e: &Entry| matches!(e.phase, Phase::End { at, .. } if at.elapsed() >= UNDO_RESULT_KEEP);
        slot.entry.as_ref().filter(|e| !old(e)).map(Entry::view)
    }

    /// Marked at each change of the switch with an undo.
    pub(crate) fn changes(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }
}

/// Who asked for a switch with an undo.
pub(super) struct Asker {
    pub(super) role: Role,
    pub(super) caller: Caller,
    pub(super) peer: Peer,
}

/// The rule of a switch with an undo, for the new request and again at the end of the wait: control is on, the
/// way in of the browser still counts, and the service sees it in the home network.
async fn may_start(st: &AppState, who: &Asker, owner: Option<&str>) -> Result<(), UndoState> {
    // A new owner token ends each way in, also a Bearer, of which the service knows no more than the token.
    let same_owner = owner.is_some() && owner_now(st).as_deref() == owner;
    if !same_owner || control_off(st, who.role).is_some() || !still_in(st, &who.caller).await {
        return Err(UndoState::NoAccess);
    }
    if !at_home(st, &who.caller, who.peer) {
        return Err(UndoState::NotHome);
    }
    Ok(())
}

/// Whether the service sees this browser in the home network.
pub(super) fn at_home(st: &AppState, caller: &Caller, peer: Peer) -> bool {
    request_state(st, caller.host, peer) == HomeState::Home
}

/// Takes a (validated) switch that starts after [`UNDO_WAIT`], also when the page that asked is closed.
pub(super) async fn accept(st: &AppState, ctl: ControlHandle, who: Asker, req: SessionRequest) -> Result<Response, ApiError> {
    let owner = owner_now(st);
    match may_start(st, &who, owner.as_deref()).await {
        Ok(()) => {}
        Err(UndoState::NoAccess) => return Err(ApiError(StatusCode::FORBIDDEN, "this device has no access any more".into())),
        Err(_) => return Err(ApiError(StatusCode::CONFLICT, "the undo works only on the home network: ask first".into())),
    }
    let mut id = [0u8; 4];
    getrandom::fill(&mut id).map_err(super::internal)?;
    let Place { view, ends, cancelled } = match st.switches.wait(u32::from_le_bytes(id), req.point.clone()) {
        Ok(place) => place,
        Err(refused) => return Ok(refused.into_response()),
    };
    let task = Waiting { st: st.clone(), id: view.id, ends, who, owner };
    tokio::spawn(async move { task.run(ctl, req, cancelled).await });
    Ok((StatusCode::ACCEPTED, super::json_body(&view)).into_response())
}

/// The task of one switch. When it ends without a result (the service stops, a fault), the place gets free:
/// else each switch would be refused until a restart.
struct Waiting {
    st: AppState,
    id: u32,
    ends: Instant,
    who: Asker,
    /// The fingerprint of the owner token at the request.
    owner: Option<String>,
}

impl Waiting {
    async fn run(&self, ctl: ControlHandle, req: SessionRequest, cancelled: oneshot::Receiver<()>) {
        let switches = &self.st.switches;
        let mut stop = self.st.stop.clone();
        let wait = async {
            tokio::time::sleep_until(self.ends).await;
            may_start(&self.st, &self.who, self.owner.as_deref()).await
        };
        let allowed = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => return,
            _ = cancelled => return,
            allowed = wait => allowed,
        };
        if let Err(why) = allowed {
            return switches.refuse(self.id, why);
        }
        // Between the rule and this line a cancel can win: then nothing starts.
        if !switches.begin(self.id) {
            return;
        }
        let started = tokio::select! {
            _ = stop.wait_for(|v| *v) => return,
            started = start(&ctl, req) => started,
        };
        match started {
            Ok(_) => switches.end(self.id, UndoState::Started, None),
            // Only the wait for the answer ended: the run loop does not drop the switch.
            Err(ApiError(StatusCode::GATEWAY_TIMEOUT, _)) => {
                tracing::warn!("web: no answer yet about a new measurement; it can still start");
                switches.end(self.id, UndoState::Unknown, None);
            }
            Err(ApiError(_, e)) => {
                // The cause is in the line of the run loop, or in the answer of `GET /api/control`.
                tracing::warn!("web: a new measurement did not start after its wait");
                switches.end(self.id, UndoState::Failed, Some(e));
            }
        }
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.st.switches.forget(self.id);
    }
}
