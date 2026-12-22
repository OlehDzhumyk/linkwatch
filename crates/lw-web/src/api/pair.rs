//! Pairing for the device command `linkwatch web approve` (task 0443 step 2,
//! docs/design/web-pairing.md §6, §7): the waiting list and the approval, owner only. The answers
//! never hold the owner token or a wait secret.

use super::auth::{ControlOff, require_post_auth};
use super::{ApiError, ApiResult, json_body};
use crate::caller::{By, Caller};
use crate::guests::KeyKind;
use crate::pairing::{Approve, Code};
use crate::pairing_routes::{Choice, Refused};
use crate::token::Access;
use crate::{AppState, Role};
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde::{Deserialize, Serialize};

/// Why pairing cannot give a token now: no token at all, or a bad token file.
pub(crate) fn pairing_off(st: &AppState) -> Option<&'static str> {
    match st.tokens.access() {
        Access::Token(_) => None,
        Access::Open => Some(ControlOff::NoToken.reason()),
        Access::Locked => Some(ControlOff::BadTokenFile.reason()),
    }
}

/// One waiting browser in `GET /api/pair`.
#[derive(Serialize)]
struct Waiting {
    code: String,
    age_s: u64,
    ip: String,
    user_agent: String,
}

/// `GET /api/pair`: the browsers that wait for an approval, oldest first.
pub(super) async fn pair_list(State(st): State<AppState>, Extension(role): Extension<Role>) -> ApiResult {
    if let Some(why) = pairing_off(&st) {
        return Err(ApiError(StatusCode::FORBIDDEN, why.into()));
    }
    // `view = "open"` lets a GET through without the token: the list is for the owner only.
    if !role.owner() {
        return Err(ApiError(StatusCode::UNAUTHORIZED, "sign in as the owner to see waiting browsers".into()));
    }
    let list: Vec<Waiting> = {
        let mut p = st.pairing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = p.now();
        p.waiting(now)
            .into_iter()
            .map(|e| Waiting { code: e.code.shown(), age_s: e.age(now).as_secs(), ip: e.ip.to_string(), user_agent: e.ua.clone() })
            .collect()
    };
    Ok(json_body(&list))
}

#[derive(Deserialize)]
struct ApproveRequest {
    code: String,
    kind: String,
    /// The name of a view-only guest; default `guest-<first 4 of the code>`.
    #[serde(default)]
    name: Option<String>,
}

/// `POST /api/pair/approve` answer.
#[derive(Serialize)]
struct Approved {
    code: String,
    ip: String,
    user_agent: String,
    kind: &'static str,
    /// The name of its key: `web revoke` takes it.
    name: String,
}

/// `POST /api/pair/approve` `{"code": "...", "kind": "full" | "view", "name"?: "..."}`: same origin
/// and JSON, as every POST. An approval that cannot add its key gets 409; one with an old cookie, or
/// for full access without a host request, 403.
pub(super) async fn pair_approve(
    State(st): State<AppState>,
    Extension(caller): Extension<Caller>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    require_post_auth(&st, &headers, pairing_off(&st).unwrap_or(""))?;
    let req: ApproveRequest =
        serde_json::from_slice(&body).map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("invalid request: {e}")))?;
    let code = Code::parse(&req.code).ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "a code has 8 letters and digits".into()))?;
    let (key_kind, kind) = match req.kind.as_str() {
        "full" => (KeyKind::Full, "full"),
        "view" => (KeyKind::View, "view"),
        _ => return Err(ApiError(StatusCode::BAD_REQUEST, "kind must be \"full\" or \"view\"".into())),
    };
    let made_by = if caller.by == Some(By::Bearer) { "command" } else { "access" };
    match crate::pairing_routes::approve(&st, &caller, &code, &Choice { kind: key_kind, name: req.name.as_deref(), made_by }) {
        Ok(seen) => Ok(json_body(&Approved { code: code.shown(), ip: seen.ip.to_string(), user_agent: seen.ua, kind, name: seen.name })),
        Err(Refused::NotHost) => {
            let why = "only the measuring computer gives full access: sudo linkwatch web approve <code>";
            Err(ApiError(StatusCode::FORBIDDEN, why.into()))
        }
        Err(Refused::OldCookie) => Err(ApiError(
            StatusCode::FORBIDDEN,
            "load the page again, then approve the browser; if you see this again, sign in again with the token".into(),
        )),
        Err(Refused::Table(Approve::Already)) => Err(ApiError(StatusCode::CONFLICT, format!("code {} is already approved", code.shown()))),
        Err(Refused::Guest(e)) => Err(ApiError(StatusCode::CONFLICT, e.text())),
        Err(Refused::Table(_)) => Err(ApiError(StatusCode::NOT_FOUND, format!("no waiting sign-in with code {}", code.shown()))),
    }
}
