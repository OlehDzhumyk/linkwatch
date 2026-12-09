//! Guest credentials for the owner (task 0443 step 3, docs/design/web-pairing.md §8):
//! `GET /api/credentials` lists the guests, `POST /api/credentials/revoke` removes one or all.
//! A guest never reaches here (the guard refuses it). No answer holds a secret or a hash.

use super::auth::require_post_auth;
use super::{ApiError, ApiResult, json_body, pairing_off};
use crate::guests::{GuestError, Which};
use crate::token::Access;
use crate::{AppState, Role};
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde::{Deserialize, Serialize};

/// One guest in `GET /api/credentials`.
#[derive(Serialize)]
struct Listed {
    name: String,
    kind: &'static str,
    created: String,
    made_by: String,
}

fn guest_error(e: &GuestError) -> ApiError {
    let status = match e {
        GuestError::NotFound => StatusCode::NOT_FOUND,
        GuestError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        GuestError::Write(_) => StatusCode::INTERNAL_SERVER_ERROR,
        GuestError::BadFile | GuestError::Refused(_) => StatusCode::CONFLICT,
    };
    ApiError(status, e.text())
}

/// The owner token of now, or the refusal: no token to compare guests with (open, locked).
fn owner_token(st: &AppState) -> Result<std::sync::Arc<str>, ApiError> {
    match st.tokens.access() {
        Access::Token(t) => Ok(t),
        Access::Open | Access::Locked => Err(ApiError(StatusCode::FORBIDDEN, pairing_off(st).unwrap_or("").into())),
    }
}

/// `GET /api/credentials`: the guests (view-only credentials), oldest first.
pub(super) async fn credentials_list(State(st): State<AppState>, Extension(role): Extension<Role>) -> ApiResult {
    let owner = owner_token(&st)?;
    // `view = "open"` lets a GET through without the token: the list is for the owner only.
    if !role.owner() {
        return Err(ApiError(StatusCode::UNAUTHORIZED, "sign in as the owner to see the guests".into()));
    }
    let list = st.guests.list(&owner).map_err(|e| guest_error(&e))?;
    let out: Vec<Listed> =
        list.into_iter().map(|g| Listed { name: g.name, kind: "view", created: g.created, made_by: g.made_by }).collect();
    Ok(json_body(&out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevokeRequest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    all: bool,
}

#[derive(Serialize)]
struct Revoked {
    revoked: usize,
}

/// `POST /api/credentials/revoke` `{"name": "..."}` or `{"all": true}`: the guest's next request
/// gets the sign-in page; an open live stream of it ends within 1 s.
pub(super) async fn credentials_revoke(State(st): State<AppState>, headers: HeaderMap, body: axum::body::Bytes) -> ApiResult {
    require_post_auth(&st, &headers, pairing_off(&st).unwrap_or(""))?;
    let owner = owner_token(&st)?;
    let req: RevokeRequest =
        serde_json::from_slice(&body).map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("invalid request: {e}")))?;
    let which = match (&req.name, req.all) {
        (Some(n), false) => Which::Name(n),
        (None, true) => Which::All,
        _ => return Err(ApiError(StatusCode::BAD_REQUEST, "give either \"name\" or \"all\": true".into())),
    };
    let revoked = st.guests.revoke(&owner, &which).map_err(|e| guest_error(&e))?;
    let what = if let Which::Name(n) = which { n } else { "all guests" };
    tracing::info!("web: guest access revoked: {what} ({revoked})");
    Ok(json_body(&Revoked { revoked }))
}
