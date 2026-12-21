//! Checks for requests that change state: token, same origin, JSON body, rate limit, and the
//! reason why measurement control is off.

use super::ApiError;
use crate::caller::{By, Caller};
use crate::token::Access;
use crate::{AppState, Role};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

pub(super) const NO_TOKEN: &str = "set [web] token to enable control";
/// The reason for a guest: the same words as the refusal of the guard (`access::view_refused`).
const VIEW_ONLY: &str = "view-only access: ask the owner for full access";

/// Why measurement control is off. The UI words each case (task 0440, review f4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) enum ControlOff {
    /// No web token at all.
    NoToken,
    /// The token file is not valid.
    BadTokenFile,
    /// This browser has not signed in (`view = "open"`).
    ReadOnly,
    /// This browser has a guest (view-only) credential (task 0443 step 3).
    ViewOnly,
    /// This process has no measurement to control.
    Unavailable,
}

impl ControlOff {
    /// The English reason of the API (`reason`).
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::NoToken => NO_TOKEN,
            Self::BadTokenFile => "the web token file is not valid: run `linkwatch check` on the device",
            Self::ReadOnly => "read-only view: sign in at /signin to control measurements",
            Self::ViewOnly => VIEW_ONLY,
            Self::Unavailable => "measurement control is not available in this process",
        }
    }
}

/// Why control is off for `role`, or None when on. The guard has already given every request
/// that reaches a handler its role.
pub(super) fn control_off(st: &AppState, role: Role) -> Option<ControlOff> {
    match st.tokens.access() {
        Access::Open => return Some(ControlOff::NoToken),
        Access::Locked => return Some(ControlOff::BadTokenFile),
        Access::Token(_) => {}
    }
    match role {
        Role::Anonymous => Some(ControlOff::ReadOnly),
        Role::View => Some(ControlOff::ViewOnly),
        Role::Owner if st.control.is_none() => Some(ControlOff::Unavailable),
        Role::Owner => None,
    }
}

/// Who this client is for the UI (`ControlResponse.access`, task 0443 step 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) enum ControlAccess {
    /// Signed in with the owner token.
    Owner,
    /// Signed in with a guest (view-only) credential.
    View,
    /// No token on the server, or a read without sign-in (`view = "open"`).
    Open,
}

pub(super) fn control_access(st: &AppState, role: Role) -> ControlAccess {
    match (st.tokens.access(), role) {
        (Access::Open, _) | (_, Role::Anonymous) => ControlAccess::Open,
        (_, Role::Owner) => ControlAccess::Owner,
        (_, Role::View) => ControlAccess::View,
    }
}

/// Host part of an `Origin` value (`scheme://host[:port]`), or None when it is not one.
fn origin_host(origin: &str) -> Option<&str> {
    let rest = origin.strip_prefix("http://").or_else(|| origin.strip_prefix("https://"))?;
    (!rest.is_empty() && !rest.contains('/')).then_some(rest)
}

/// A request header as text (None when absent or not UTF-8).
fn header_text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// CSRF defence, the one rule for sign-in, pairing and the JSON POSTs: an `Origin` header, when
/// present, must name this host; a browser that says the request is cross-site is refused too.
/// Pages send `Referrer-Policy: same-origin` (task 0475), so a browser form POST carries the real
/// `Origin`, also on plain HTTP where no `Sec-Fetch-*` is sent. `Origin: null` (a page with
/// another policy) counts as this site only with `Sec-Fetch-Site: same-origin`. Other sources of
/// `null` (a sandboxed frame, a `data:` page) never arrive as `same-origin`.
pub(crate) fn same_origin(headers: &HeaderMap) -> bool {
    let site = header_text(headers, "sec-fetch-site");
    if site.is_some_and(|v| v.eq_ignore_ascii_case("cross-site")) {
        return false;
    }
    let Some(origin) = headers.get(header::ORIGIN) else { return true };
    if origin.as_bytes() == b"null" {
        return site.is_some_and(|v| v.eq_ignore_ascii_case("same-origin"));
    }
    match (origin.to_str().ok().and_then(origin_host), header_text(headers, "host")) {
        (Some(o), Some(h)) => o.eq_ignore_ascii_case(h),
        _ => false,
    }
}

fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"))
}

pub(super) fn rate_limited(
    slot: &std::sync::Mutex<Option<std::time::Instant>>,
    min_interval: std::time::Duration,
    action: &str,
) -> Option<Response> {
    let mut last = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = *last {
        let since = t.elapsed();
        if since < min_interval {
            let wait = (min_interval - since).as_secs() + 1;
            let mut r = ApiError(StatusCode::TOO_MANY_REQUESTS, format!("wait {wait} s before the next {action}")).into_response();
            if let Ok(v) = HeaderValue::from_str(&wait.to_string()) {
                r.headers_mut().insert(header::RETRY_AFTER, v);
            }
            return Some(r);
        }
    }
    *last = Some(std::time::Instant::now());
    None
}

/// A POST with a cookie needs an `Origin` (home-mode.md §3); [`require_post_auth`] compares it with
/// the host. Only the owner token as Bearer may leave it out. The key and pairing routes ask this;
/// task 0567 takes the other POSTs.
pub(super) fn require_post_origin(caller: &Caller, headers: &HeaderMap) -> Result<(), ApiError> {
    if caller.by != Some(By::Bearer) && !headers.contains_key(header::ORIGIN) {
        return Err(ApiError(StatusCode::FORBIDDEN, "a request with a cookie needs an Origin header".into()));
    }
    Ok(())
}

pub(super) fn require_post_auth(st: &AppState, headers: &HeaderMap, no_token_msg: &str) -> Result<(), ApiError> {
    if !matches!(st.tokens.access(), Access::Token(_)) {
        return Err(ApiError(StatusCode::FORBIDDEN, no_token_msg.into()));
    }
    if !same_origin(headers) {
        return Err(ApiError(StatusCode::FORBIDDEN, "cross-origin request refused".into()));
    }
    if !is_json(headers) {
        return Err(ApiError(StatusCode::UNSUPPORTED_MEDIA_TYPE, "Content-Type must be application/json".into()));
    }
    Ok(())
}
