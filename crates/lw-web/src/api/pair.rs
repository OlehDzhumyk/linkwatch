//! Pairing for the device command `linkwatch web approve` (task 0443 step 2,
//! docs/design/web-pairing.md §6, §7) and for the access page (task 0568, home-mode.md §5): the
//! waiting list, the match of a typed code, the approval and the rejection, owner only. The answers
//! never hold the owner token or a wait secret. Only [`Caller::host_command`] gets a code in an
//! answer: a script in a signed-in page does not get the codes, a person must read one from the new browser.

use super::auth::{ControlOff, require_key, require_post_auth};
use super::{ApiError, ApiResult, json_body};
use crate::caller::{By, Caller};
use crate::guests::KeyKind;
use crate::pairing::{Approve, Entry, Pairing, Typed};
use crate::pairing_routes::{Choice, Refused};
use crate::token::Access;
use crate::{AppState, Peer, Role};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::sync::{MutexGuard, PoisonError};
use std::time::Duration;

/// Why pairing cannot give a token now: no token at all, or a bad token file.
pub(crate) fn pairing_off(st: &AppState) -> Option<&'static str> {
    match st.tokens.access() {
        Access::Token(_) => None,
        Access::Open => Some(ControlOff::NoToken.reason()),
        Access::Locked => Some(ControlOff::BadTokenFile.reason()),
    }
}

fn lock(st: &AppState) -> MutexGuard<'_, Pairing> {
    st.pairing.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One waiting browser in `GET /api/pair` for the command.
#[derive(Serialize)]
struct Waiting {
    code: String,
    age_s: u64,
    ip: String,
    user_agent: String,
}

/// One waiting browser for every other owner: no code and no part of it.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct WaitingDevice {
    id: String,
    /// Browser and system from a fixed list; null when not known.
    label: Option<String>,
    ip: String,
    /// The path of this host that it came through; null when it is no measured path (loopback, VPN).
    path: Option<PathName>,
    age_s: u64,
}

/// A path of this host.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
struct PathName {
    iface: String,
    /// The Wi-Fi network; null for a cable.
    network: Option<String>,
}

/// The path with the own address `local` of a connection.
fn path_name(st: &AppState, local: Option<IpAddr>) -> Option<PathName> {
    let local = local?.to_canonical();
    st.live.read(|s| {
        let has = |i: &&crate::live::IfaceLive| {
            // An unread link names no address: the path of the connection is then not known.
            i.last.as_ref().and_then(|s| s.link.as_ref()).is_some_and(|l| match local {
                IpAddr::V4(a) => l.ipv4 == Some(a),
                IpAddr::V6(a) => l.v6.ipv6 == Some(a),
            })
        };
        let of = |i: &crate::live::IfaceLive| PathName {
            iface: i.name.clone(),
            network: i.wifi.as_ref().filter(|w| w.connected).and_then(|w| w.ssid.clone()),
        };
        s.ifaces.values().find(has).map(of)
    })
}

fn device(st: &AppState, e: &Entry, now: Duration) -> WaitingDevice {
    WaitingDevice {
        id: e.id.clone(),
        label: crate::keys::label(&e.ua),
        ip: e.from.ip.to_string(),
        path: path_name(st, e.from.local),
        age_s: e.age(now).as_secs(),
    }
}

/// `GET /api/pair`: the browsers that wait for an approval, oldest first.
pub(super) async fn pair_list(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Extension(caller): Extension<Caller>,
) -> ApiResult {
    if let Some(why) = pairing_off(&st) {
        return Err(ApiError(StatusCode::FORBIDDEN, why.into()));
    }
    // `view = "open"` lets a GET through without the token: the list is for the owner only.
    if !role.owner() {
        return Err(ApiError(StatusCode::UNAUTHORIZED, "sign in as the owner to see waiting browsers".into()));
    }
    require_key(&caller)?;
    let mut p = lock(&st);
    let now = p.now();
    let entries = p.waiting(now);
    if !caller.host_command() {
        return Ok(json_body(&entries.into_iter().map(|e| device(&st, e, now)).collect::<Vec<_>>()));
    }
    let with_code =
        |e: &Entry| Waiting { code: e.code.shown(), age_s: e.age(now).as_secs(), ip: e.from.ip.to_string(), user_agent: e.ua.clone() };
    Ok(json_body(&entries.into_iter().map(with_code).collect::<Vec<_>>()))
}

/// The body of a POST after its checks: same origin and JSON, as every POST, and a caller with a sign-in of
/// its own. The guard let only an owner through.
fn request<T: DeserializeOwned>(st: &AppState, caller: &Caller, headers: &HeaderMap, body: &[u8]) -> Result<T, ApiError> {
    require_post_auth(st, headers, pairing_off(st).unwrap_or(""))?;
    require_key(caller)?;
    serde_json::from_slice(body).map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("invalid request: {e}")))
}

fn typed(code: &str) -> Result<Typed, ApiError> {
    Typed::parse(code).ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "a code has 8 letters and digits; the first 4 are enough".into()))
}

fn no_such_code() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "no waiting sign-in with this code".into())
}

#[derive(Deserialize)]
struct MatchRequest {
    code: String,
}

/// `POST /api/pair/match` `{"code": "..."}`: the one browser that waits with this code (4 or 8
/// characters), so that a person sees it before "Let in". It changes nothing.
pub(super) async fn pair_match(
    State(st): State<AppState>,
    Extension(caller): Extension<Caller>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    let req: MatchRequest = request(&st, &caller, &headers, &body)?;
    let code = typed(&req.code)?;
    let mut p = lock(&st);
    let now = p.now();
    let found = p.by_code(now, &code).filter(|e| !e.approved()).ok_or_else(no_such_code)?;
    Ok(json_body(&device(&st, found, now)))
}

#[derive(Deserialize)]
struct RejectRequest {
    id: String,
}

/// `POST /api/pair/reject` answer.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct Rejected {
    /// Always true: a request that is not there any more gets 404.
    rejected: bool,
    /// The address gets no new code for 10 minutes. False for an address of this host (task 0569).
    blocked: bool,
}

/// `POST /api/pair/reject` `{"id": "..."}`: ends a waiting browser, or an approval that it has not
/// claimed yet. Its address gets no new code for [`PAIR_BLOCK_S`](crate::limits::PAIR_BLOCK_S).
pub(super) async fn pair_reject(
    State(st): State<AppState>,
    Extension(caller): Extension<Caller>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    let req: RejectRequest = request(&st, &caller, &headers, &body)?;
    let mut p = lock(&st);
    let now = p.now();
    let Some(blocked) = p.reject(now, &req.id) else {
        return Err(ApiError(StatusCode::NOT_FOUND, "this browser does not wait any more; if it is signed in, revoke it".into()));
    };
    tracing::info!("web: a waiting browser was rejected");
    Ok(json_body(&Rejected { rejected: true, blocked }))
}

#[derive(Deserialize)]
struct ApproveRequest {
    /// The first 4 characters, or all 8.
    code: String,
    kind: String,
    /// The name of a view-only guest; default `guest-<first 4 of the code>`.
    #[serde(default)]
    name: Option<String>,
    /// The `id` of the browser that the page showed.
    #[serde(default)]
    id: Option<String>,
}

/// `POST /api/pair/approve` answer.
#[derive(Serialize)]
struct Approved {
    /// Only for the command.
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
    ip: String,
    user_agent: String,
    kind: &'static str,
    /// The name of its key: `web revoke` takes it.
    name: String,
}

/// Why an owner that may let a device in for viewing cannot do it now. The access page words each one.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
enum ApproveProblem {
    /// Home mode is on and this device is not at home.
    NotHome,
    /// A sign-in from before the update: the next page load gives this browser a key.
    OldSignIn,
}

/// The 403 of `POST /api/pair/approve` with its cause.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ApproveRefused {
    error: String,
    code: ApproveProblem,
}

fn refused(code: ApproveProblem, why: &str) -> Response {
    (StatusCode::FORBIDDEN, Json(ApproveRefused { error: why.into(), code })).into_response()
}

/// `POST /api/pair/approve` `{"code": "...", "kind": "full" | "view", "name"?: "...", "id"?: "..."}`.
/// An approval that cannot add its key gets 409; one with an old cookie, or for full access without
/// a host request, or from a device that is not at home while home mode is on, 403.
pub(super) async fn pair_approve(
    State(st): State<AppState>,
    Extension(caller): Extension<Caller>,
    Extension(peer): Extension<Peer>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    let req: ApproveRequest = request(&st, &caller, &headers, &body)?;
    let code = typed(&req.code)?;
    let (key_kind, kind) = match req.kind.as_str() {
        "full" => (KeyKind::Full, "full"),
        "view" => (KeyKind::View, "view"),
        _ => return Err(ApiError(StatusCode::BAD_REQUEST, "kind must be \"full\" or \"view\"".into())),
    };
    let made_by = if caller.by == Some(By::Bearer) { "command" } else { "access" };
    let choice = Choice { kind: key_kind, name: req.name.as_deref(), made_by, id: req.id.as_deref() };
    match crate::pairing_routes::approve(&st, &caller, peer, &code, &choice) {
        Ok(seen) => {
            let code = caller.host_command().then(|| seen.code.shown());
            Ok(json_body(&Approved { code, ip: seen.ip.to_string(), user_agent: seen.ua, kind, name: seen.name }))
        }
        Err(Refused::NotHost) => {
            let why = "only the measuring computer gives full access: sudo linkwatch web approve <code>";
            Err(ApiError(StatusCode::FORBIDDEN, why.into()))
        }
        Err(Refused::NoKey) => Err(ApiError(StatusCode::FORBIDDEN, crate::everyone::NO_KEY.into())),
        Err(Refused::NotHome) => {
            let why = "linkwatch does not see this device in your home network now, so only the measuring computer lets a device in: \
                       sudo linkwatch web approve <code> --view. If this browser is on that computer, open linkwatch with: \
                       sudo linkwatch web open";
            Ok(refused(ApproveProblem::NotHome, why))
        }
        Err(Refused::OldCookie) => {
            let why = "load the page again, then approve the browser; if you see this again, sign in again with the token";
            Ok(refused(ApproveProblem::OldSignIn, why))
        }
        Err(Refused::Table(Approve::Already)) => Err(ApiError(StatusCode::CONFLICT, "this code is already approved".into())),
        Err(Refused::Guest(e)) => Err(ApiError(StatusCode::CONFLICT, e.text())),
        Err(Refused::Table(_)) => Err(no_such_code()),
    }
}
