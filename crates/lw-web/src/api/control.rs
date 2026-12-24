//! System tab: measurement control (`GET /api/control`, `POST /api/control/session`, `POST /api/control/cancel`).
//! The switch that waits 5 s for a cancel is in `undo`.

use super::auth::{ControlAccess, ControlOff, NO_TOKEN, control_access, control_off, require_post_auth};
use super::guest_names::Reader;
use super::guest_view::{aliased_json_for, answer};
use super::index::index_sessions;
use super::undo::{self, UndoResponse};
use super::{ApiError, ApiResult, blocking, json_body};
use crate::caller::Caller;
use crate::control::{ControlHandle, SendError, SessionRequest};
use crate::{AppState, Peer, Role};
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Shortest time between two accepted session switches.
pub(crate) const SWITCH_MIN_INTERVAL: std::time::Duration = std::time::Duration::from_secs(10);
/// Largest accepted request body of the POST routes of this file (and of others in `api`).
pub(crate) const CONTROL_BODY_LIMIT: usize = 4096;
/// How long a switch may take (tasks stop, summary, new session opens).
const SWITCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// Most suggestions of earlier points.
const MAX_KNOWN_POINTS: usize = 50;

/// `GET /api/control`: whether this client may switch sessions, and the current choice.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ControlResponse {
    pub enabled: bool,
    /// Why control is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reason: Option<String>,
    /// Why control is off, as a code for the UI text.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub off: Option<ControlOff>,
    pub point: Option<String>,
    pub label: Option<String>,
    pub note: Option<String>,
    pub session: Option<String>,
    pub started: Option<DateTime<Utc>>,
    /// A site file is configured: the point must be one of its points. Otherwise the point
    /// is free text (1..=64 of `[A-Za-z0-9 _./-]`).
    pub site: bool,
    /// Points of earlier sessions (and the running one), newest first, for suggestions.
    pub known_points: Vec<String>,
    pub min_interval_s: u32,
    /// Who this client is: the owner, a guest (view only), or open (no token, or not signed in).
    pub access: ControlAccess,
    /// The undo at home. Only for an owner: for all others its absence says nothing about the network.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub undo: Option<UndoResponse>,
}

/// `POST /api/control/session` answer: id of the new session.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ControlSessionResponse {
    pub session: String,
}

pub(super) async fn control_get(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Extension(caller): Extension<Caller>,
    Extension(peer): Extension<Peer>,
) -> ApiResult {
    let data_dir = st.data_dir.clone();
    let cache = st.index.clone();
    let cur =
        st.live.read(|s| s.session.as_ref().map(|m| (m.session.clone(), m.point.clone(), m.label.clone(), m.note.clone(), m.started)));
    let cur_point = cur.as_ref().and_then(|c| c.1.clone());
    let known_points = blocking(&st, move || {
        let mut out: Vec<String> = Vec::new();
        if let Some(p) = cur_point {
            out.push(p);
        }
        for s in index_sessions(&data_dir, &cache).iter().rev() {
            if let Some(p) = &s.point
                && !out.contains(p)
            {
                out.push(p.clone());
                if out.len() >= MAX_KNOWN_POINTS {
                    break;
                }
            }
        }
        out
    })
    .await?;
    let off = control_off(&st, role);
    let undo = off.is_none().then(|| UndoResponse { available: undo::at_home(&st, &caller, peer), switch: st.switches.view() });
    let (session, point, label, note, started) = match cur {
        Some((id, p, l, n, t)) => (Some(id), p, l, n, Some(t)),
        None => (None, None, None, None, None),
    };
    let mut body = ControlResponse {
        enabled: off.is_none(),
        reason: off.map(|o| o.reason().to_string()),
        off,
        point,
        label,
        note,
        session,
        started,
        site: st.site.is_some(),
        known_points,
        min_interval_s: SWITCH_MIN_INTERVAL.as_secs() as u32,
        access: control_access(&st, role),
        undo,
    };
    // Review 0491 r1 f2, task 0840: the note, the label and the names of places are for the owner only.
    let reader = Reader::of(&st, role).await;
    let of = reader.clone();
    let answered = move || {
        if let Some(names) = of.names() {
            super::guest_view::strip_control(&mut body, names);
        }
        aliased_json_for(&body, &of)
    };
    Ok(answer(&reader, answered).await)
}

/// The body of `POST /api/control/session`: a [`SessionRequest`], and whether it may wait for a cancel in place
/// of the question of the page.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SwitchBody {
    #[serde(default)]
    point: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    undo: bool,
}

/// The body of `POST /api/control/cancel`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CancelBody {
    /// `UndoSwitch.id`
    id: u32,
}

/// The checks of each POST here, beside the guard: the owner (a guest never reaches here: the guard refuses its
/// POST), the same origin and JSON.
fn control_of(st: &AppState, role: Role, headers: &HeaderMap) -> Result<ControlHandle, ApiError> {
    if let Some(r) = control_off(st, role) {
        return Err(ApiError(StatusCode::FORBIDDEN, r.reason().into()));
    }
    let Some(ctl) = st.control.clone() else {
        return Err(ApiError(StatusCode::FORBIDDEN, NO_TOKEN.into()));
    };
    require_post_auth(st, headers, NO_TOKEN)?;
    Ok(ctl)
}

fn parsed<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, ApiError> {
    serde_json::from_slice(body).map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("invalid request: {e}")))
}

/// Starts a new session with `{point?, label?, note?, undo?}`, at most one switch per 10 s. With `undo` it waits
/// 5 s for a cancel, and only when the service sees the browser in the home network (task 0573).
pub(super) async fn control_session(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Extension(caller): Extension<Caller>,
    Extension(peer): Extension<Peer>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    let ctl = control_of(&st, role, &headers)?;
    let SwitchBody { point, label, note, undo } = parsed(&body)?;
    let req = SessionRequest { point, label, note };
    let req = req.validated(st.site.as_deref()).map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
    if undo {
        return undo::accept(&st, ctl, undo::Asker { role, caller, peer }, req).await;
    }
    if let Err(refused) = st.switches.take() {
        return Ok(refused.into_response());
    }
    start(&ctl, req).await.map(|session| json_body(&ControlSessionResponse { session }))
}

/// Gives the switch to the run loop and waits for the id of the new session.
pub(super) async fn start(ctl: &ControlHandle, req: SessionRequest) -> Result<String, ApiError> {
    match tokio::time::timeout(SWITCH_TIMEOUT, ctl.start_session(req)).await {
        Ok(Ok(session)) => Ok(session),
        Ok(Err(SendError::Busy)) => Err(ApiError(StatusCode::CONFLICT, "another switch is in progress".into())),
        Ok(Err(SendError::Closed)) => Err(ApiError(StatusCode::SERVICE_UNAVAILABLE, "the monitor is stopping".into())),
        Ok(Err(SendError::Failed(e))) => Err(ApiError(StatusCode::INTERNAL_SERVER_ERROR, e)),
        Err(_) => Err(ApiError(StatusCode::GATEWAY_TIMEOUT, "the switch takes too long; reload the page later".into())),
    }
}

/// Cancels the switch that waits, from any browser of an owner. Never the running measurement: after the start
/// the answer is 409.
pub(super) async fn control_cancel(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    control_of(&st, role, &headers)?;
    let CancelBody { id } = parsed(&body)?;
    st.switches.cancel(id).map(|s| json_body(&s)).map_err(|why| ApiError(StatusCode::CONFLICT, why.into()))
}
