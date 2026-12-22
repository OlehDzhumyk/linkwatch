//! `POST /api/host/link` for the command `linkwatch web open` (task 0567, docs/design/home-mode.md §5).

use super::auth::{require_key, require_post_auth};
use super::{ApiError, ApiResult, json_body, pairing_off};
use crate::AppState;
use crate::caller::Caller;
use crate::token::Access;
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde::Serialize;

#[derive(Serialize)]
struct NewLink {
    /// The `code` of `/open`.
    code: String,
    life_s: u64,
}

/// Makes the sign-in link of this computer; the link before it ends. Only for the owner token as
/// Bearer from the host: only a command of root gets a code (home-mode.md §7). That does not contain a
/// copied `host` key: it can still approve a `full` key.
pub(super) async fn host_link(State(st): State<AppState>, Extension(caller): Extension<Caller>, headers: HeaderMap) -> ApiResult {
    require_post_auth(&st, &headers, pairing_off(&st).unwrap_or(""))?;
    require_key(&caller)?;
    let Access::Token(owner) = st.tokens.access() else {
        return Err(ApiError(StatusCode::FORBIDDEN, pairing_off(&st).unwrap_or("").into()));
    };
    if !caller.host_command() {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "only a command on the computer that runs linkwatch makes this link: sudo linkwatch web open".into(),
        ));
    }
    let code = st.host_link.make(st.host_link.now(), &owner).map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.text()))?;
    tracing::info!("web: a sign-in link for this computer was made");
    Ok(json_body(&NewLink { code, life_s: crate::limits::HOST_LINK_LIFE_S }))
}
