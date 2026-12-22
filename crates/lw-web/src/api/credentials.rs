//! The keys of the browsers for the owner (docs/design/home-mode.md §3, §4): `GET /api/credentials`
//! lists them, `POST /api/credentials/revoke` ends one or all. A guest never reaches here (the guard
//! refuses it). No answer holds a secret or a hash.

use super::auth::{require_key, require_post_auth};
use super::{ApiError, ApiResult, json_body, pairing_off};
use crate::caller::{Caller, clock};
use crate::guests::{GuestEntry, GuestError, KeyKind, Which};
use crate::token::Access;
use crate::{AppState, Role};
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde::{Deserialize, Serialize};

/// One key in `GET /api/credentials`.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct DeviceKey {
    name: String,
    kind: KeyKind,
    created: String,
    /// Absent until the clock of the host is synced: the life of the key has not started.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    expires: Option<String>,
    /// The day of the last use.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    last_used: Option<String>,
    made_by: String,
    /// The browser and the system in fixed words.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    label: Option<String>,
    /// The `full` key that approved this `view` key.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    approved_by: Option<String>,
    /// The key of the browser that asks (task 0569). A `host` key counts only on the host itself, so
    /// an own key of this kind says that the browser is on the measuring computer.
    own: bool,
}

impl DeviceKey {
    /// `own`: the hash of the key of the caller.
    fn new(g: GuestEntry, own: Option<&str>) -> Self {
        let expires = (!g.undated()).then_some(g.expires);
        Self {
            own: own == Some(g.secret_sha256.as_str()),
            name: g.name,
            kind: g.kind,
            created: g.created,
            expires,
            last_used: g.last_used,
            made_by: g.made_by,
            label: g.label,
            approved_by: g.approved_by,
        }
    }
}

fn guest_error(e: &GuestError) -> ApiError {
    let status = match e {
        GuestError::NotFound => StatusCode::NOT_FOUND,
        GuestError::Forbidden(_) => StatusCode::FORBIDDEN,
        GuestError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        GuestError::Write(_) => StatusCode::INTERNAL_SERVER_ERROR,
        GuestError::BadFile | GuestError::Refused(_) | GuestError::OldCookieKeys | GuestError::NoApprover => StatusCode::CONFLICT,
    };
    ApiError(status, e.text())
}

/// The owner token of now, or the refusal: no token to compare keys with (open, locked).
fn owner_token(st: &AppState) -> Result<std::sync::Arc<str>, ApiError> {
    match st.tokens.access() {
        Access::Token(t) => Ok(t),
        Access::Open | Access::Locked => Err(ApiError(StatusCode::FORBIDDEN, pairing_off(st).unwrap_or("").into())),
    }
}

/// `GET /api/credentials`: the keys of every kind that have not ended, oldest first.
pub(super) async fn credentials_list(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Extension(caller): Extension<Caller>,
) -> ApiResult {
    let owner = owner_token(&st)?;
    // `view = "open"` lets a GET through without the token: the list is for the owner only.
    if !role.owner() {
        return Err(ApiError(StatusCode::UNAUTHORIZED, "sign in as the owner to see the devices".into()));
    }
    require_key(&caller)?;
    let list = st.guests.list(&owner, &clock(&st)).map_err(|e| guest_error(&e))?;
    let out: Vec<DeviceKey> = list.into_iter().map(|g| DeviceKey::new(g, caller.key.as_deref())).collect();
    Ok(json_body(&out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevokeRequest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    all: bool,
    #[serde(default)]
    old_sign_ins: bool,
}

/// `POST /api/credentials/revoke` answer: how many keys ended.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct Revoked {
    revoked: usize,
    /// With `all`: the keys ended, but "full access for everyone" of home mode did not, because its record
    /// could not be written. Each device on the home network still gets in.
    everyone_stays: bool,
}

/// `POST /api/credentials/revoke` `{"name": "..."}`, `{"all": true}` or `{"old_sign_ins": true}`: the
/// next request of the browser gets the sign-in page; its open live stream ends within 1 s. `all` also
/// ends the choice "full access for everyone" of home mode (home-mode.md §6).
/// `Guests::revoke` decides what the caller may end (home-mode.md §3).
pub(super) async fn credentials_revoke(
    State(st): State<AppState>,
    Extension(caller): Extension<Caller>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    require_post_auth(&st, &headers, pairing_off(&st).unwrap_or(""))?;
    require_key(&caller)?;
    let owner = owner_token(&st)?;
    let req: RevokeRequest =
        serde_json::from_slice(&body).map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("invalid request: {e}")))?;
    let (which, what) = match (&req.name, req.all, req.old_sign_ins) {
        (Some(n), false, false) => (Which::Name(n), n.as_str()),
        (None, true, false) => (Which::All, "all devices and old sign-ins"),
        (None, false, true) => (Which::OldSignIns, "old sign-ins"),
        _ => {
            let why = "give one of \"name\", \"all\": true and \"old_sign_ins\": true";
            return Err(ApiError(StatusCode::BAD_REQUEST, why.into()));
        }
    };
    let revoked = st.guests.revoke(&owner, &which, &caller, &clock(&st)).map_err(|e| guest_error(&e))?;
    // Before the next step can fail: the keys have ended.
    tracing::info!("web: access revoked: {what} ({revoked})");
    let everyone_stays = matches!(which, Which::All) && super::home::end_everyone(&st).is_err();
    if everyone_stays {
        tracing::warn!("web: full access for everyone on the home network could not be turned off; run `linkwatch check`");
    }
    Ok(json_body(&Revoked { revoked, everyone_stays }))
}
