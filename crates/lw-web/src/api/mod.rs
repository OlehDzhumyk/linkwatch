//! JSON API handlers. Live endpoints read [`crate::live::Live`]; history endpoints read
//! session files on a blocking thread with hard limits on lines and results.
//!
//! One file per UI tab: `live`, `report`, `sessions`, `site` (map and plan), `router`,
//! `control` (and `undo`: its switch that waits), `pair` (pairing for the device command), `credentials` (guests, owner only). `limits` sends the thresholds that the UI shows. `auth` has the checks for requests
//! that change state and `index` the session index that several tabs share. This file has the route table, the error type and the
//! helpers that more than one tab uses.

mod auth;
mod build_thread; // task 0508
#[cfg(test)]
#[path = "tests/build_thread.rs"]
mod build_thread_tests; // task 0508
mod canary_mark;
mod cause; // task 0840
#[cfg(test)]
mod compat_tests;
mod control;
mod credentials;
mod escalate; // task 0432
mod evidence; // task 0427 part b
mod guest_names; // task 0840
mod guest_places; // task 0840
mod guest_sessions; // task 0540
mod guest_view; // task 0483 f1
mod guest_words; // task 0840
mod home; // task 0571
mod host; // task 0567
mod iface_filter; // task 0528
mod index;
mod level; // task 0431
mod limits;
mod live;
mod live_history; // task 0540
mod live_stream;
mod marks; // task 0428
mod pair;
mod report;
mod report_cache;
mod report_types;
mod router;
mod sessions;
mod site;
mod stats; // task 0429
#[cfg(test)]
mod tests;
mod undo; // task 0573

use crate::AppState;
use crate::session::LoadOpts;
use axum::Json;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
pub(crate) use control::CONTROL_BODY_LIMIT;
use control::{control_cancel, control_get, control_session};
use credentials::{credentials_list, credentials_revoke};
use guest_names::Reader;
use limits::limits;
use live::{events, minutes, scan, speed, status};
use live_stream::live_sse;
use pair::{pair_approve, pair_list, pair_match, pair_reject};
use report::{report, report_export};
use router::{advice_get, cve_routes, router_audit_routes};
use serde::{Deserialize, Serialize};
use sessions::{compare_sessions, session_events, session_summary, sessions, support_report};
use site::{plan, site};
use std::path::PathBuf;

pub(crate) use auth::{is_json, same_origin};
pub(crate) use cause::CauseLimit;
pub(crate) use guest_names::GuestNamesCache;
pub(crate) use index::SessionIndex;
pub(crate) use live_history::HistoryCache;
pub(crate) use pair::pairing_off;
pub(crate) use report_cache::{ReportCache, RunningSession, sweep_idle};
pub(crate) use undo::Switches;

/// Most lines read from one session stream for one request that reads a whole session. A longer
/// stream is read from its newest lines (`session::LoadOpts::max_lines`). The running session is
/// read incrementally and has no limit.
const MAX_SCAN_LINES: usize = 3_000_000;

/// How the web reads a whole session: like `linkwatch analyze`, but with the line limit
/// ([`MAX_SCAN_LINES`]; the report says when it cut something) and without `--reclassify`.
fn web_load_opts() -> LoadOpts {
    LoadOpts { max_lines: Some(MAX_SCAN_LINES), ..Default::default() }
}

pub(super) fn routes(state: &AppState) -> Router<AppState> {
    Router::new()
        .route("/api/status", get(status))
        .route("/api/limits", get(limits))
        .route("/api/minutes", get(minutes))
        .route("/api/events", get(events))
        .route("/api/speed", get(speed))
        .route("/api/scan", get(scan))
        .route("/api/site", get(site))
        .route("/api/sessions", get(sessions))
        .route("/api/report", get(report))
        .route("/api/report/export", get(report_export))
        .route("/api/compare", get(compare_sessions))
        .route("/api/support-report", get(support_report))
        .route("/api/sessions/{id}/summary", get(session_summary))
        .route("/api/sessions/{id}/events", get(session_events))
        .route("/api/sessions/{id}/evidence", get(evidence::evidence_list))
        .route("/api/sessions/{id}/evidence/{key}", get(evidence::evidence_one))
        .route("/api/live", get(live_sse))
        .route("/api/stats", get(stats::stats_get))
        .route("/api/plan", get(plan))
        .route("/api/control", get(control_get))
        .route("/api/control/session", post(control_session).layer(DefaultBodyLimit::max(CONTROL_BODY_LIMIT)))
        .route("/api/control/cancel", post(control_cancel).layer(DefaultBodyLimit::max(CONTROL_BODY_LIMIT)))
        .route("/api/advice", get(advice_get))
        .route("/api/pair", get(pair_list))
        .route("/api/pair/approve", post(pair_approve).layer(DefaultBodyLimit::max(CONTROL_BODY_LIMIT)))
        .route("/api/pair/match", post(pair_match).layer(DefaultBodyLimit::max(CONTROL_BODY_LIMIT)))
        .route("/api/pair/reject", post(pair_reject).layer(DefaultBodyLimit::max(CONTROL_BODY_LIMIT)))
        .route("/api/credentials", get(credentials_list))
        .route("/api/credentials/revoke", post(credentials_revoke).layer(DefaultBodyLimit::max(CONTROL_BODY_LIMIT)))
        .route("/api/home", get(home::home_get).post(home::home_post).layer(DefaultBodyLimit::max(CONTROL_BODY_LIMIT)))
        .route("/api/host/link", post(host::host_link).layer(DefaultBodyLimit::max(CONTROL_BODY_LIMIT)))
        .route("/api/start-check", post(crate::start_check::post).layer(DefaultBodyLimit::max(CONTROL_BODY_LIMIT)))
        .route("/api/level", get(level::level_get).post(level::level_post).layer(DefaultBodyLimit::max(level::LEVEL_BODY_LIMIT)))
        .route("/api/mark", post(marks::mark_post).layer(DefaultBodyLimit::max(marks::MARK_BODY_LIMIT)))
        .route("/api/marks", get(marks::marks_get))
        .merge(router_audit_routes())
        .merge(cve_routes())
        .layer(axum::middleware::from_fn_with_state(state.clone(), cause::note_cause))
}

/// [`auth::require_post_auth`] for a route that lives outside this module (`start_check`): the
/// refusal, or None when the owner asks.
pub(crate) fn owner_post(st: &AppState, headers: &HeaderMap) -> Option<Response> {
    auth::require_post_auth(st, headers, auth::NO_TOKEN).err().map(IntoResponse::into_response)
}

/// [`auth::rate_limited`] for a route that lives outside this module.
pub(crate) fn rate_limit(
    slot: &std::sync::Mutex<Option<std::time::Instant>>,
    min_interval: std::time::Duration,
    action: &str,
) -> Option<Response> {
    auth::rate_limited(slot, min_interval, action)
}

// ---------- response bodies ----------
//
// Every JSON body the UI reads is a named type here. `cargo test` writes their TypeScript
// declarations to src/web/ui/src/api/ (ts-rs); the UI imports them from there. Fields that
// are `Option` without `skip_serializing_if` are always present (`null` when unknown).

/// Body of every error response.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ErrorResponse {
    pub error: String,
}

/// Error response with a JSON body `{"error": "..."}`.
struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let cause = (self.0 == StatusCode::INTERNAL_SERVER_ERROR).then(|| cause::Cause(self.1.clone()));
        let mut resp = (self.0, Json(ErrorResponse { error: self.1 })).into_response();
        cause.into_iter().for_each(|c| drop(resp.extensions_mut().insert(c)));
        resp
    }
}

type ApiResult = Result<Response, ApiError>;

/// Events as the web API shows them: each verdict by its full name (`verdict_stored`, task 0770).
fn events_in_full<S: serde::Serializer, E: std::borrow::Borrow<crate::model::Envelope>>(events: &[E], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(events.iter().map(|e| crate::model::verdict_stored::InFull(e.borrow())))
}

/// JSON response from a body that may borrow the live state: serialise while the borrow lasts.
fn json_body<T: Serialize>(v: &T) -> Response {
    match serde_json::to_vec(v) {
        Ok(body) => ([(header::CONTENT_TYPE, HeaderValue::from_static("application/json"))], body).into_response(),
        Err(e) => internal(e).into_response(),
    }
}

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

/// Runs blocking file reads off the async threads, at most `MAX_DISK_READS` at a time. The permit
/// moves into the blocking task: a client that disconnects drops the handler, but the read goes
/// on, so the permit must stay until it ends.
async fn blocking<T: Send + 'static>(st: &AppState, f: impl FnOnce() -> T + Send + 'static) -> Result<T, ApiError> {
    let permit = disk_permit(st).await?;
    tokio::task::spawn_blocking(move || {
        let _disk = permit;
        f()
    })
    .await
    .map_err(|e| stopped(&e))
}

/// The 500 for blocking work that panicked. The text of a `JoinError` holds a task number, so each
/// request would be a new cause for the journal ([`cause::CauseLimit`]); the panic has its own line there.
fn stopped(_: &tokio::task::JoinError) -> ApiError {
    internal("the work stopped before its end (a panic)")
}

/// One of the `MAX_DISK_READS` permits for a blocking read; 503 after 10 s of waiting.
async fn disk_permit(st: &AppState) -> Result<tokio::sync::OwnedSemaphorePermit, ApiError> {
    tokio::time::timeout(std::time::Duration::from_secs(10), st.disk.clone().acquire_owned())
        .await
        .map_err(|_| ApiError(StatusCode::SERVICE_UNAVAILABLE, "busy: too many history requests".into()))?
        .map_err(internal)
}

/// How long a request waits for its turn to read whole sessions ([`build_permit`]).
///
/// One analysis of a long session takes seconds, and a pack of 8 sessions takes about eight times
/// as long on a small device. A minute lets one such request finish ahead of a viewer; a request
/// that waits longer gets 503 and can ask again, instead of hanging until the client gives up.
const BUILD_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// The one permit for work that reads whole sessions: the live report, the report export, a
/// comparison, a support pack. The analyzer of a long session is tens of megabytes, so these
/// requests run one at a time; a viewer that arrives while one runs waits for it, then usually
/// finds its result in the cache.
async fn build_permit(st: &AppState) -> Result<BuildPermit, ApiError> {
    tokio::time::timeout(BUILD_WAIT, st.report_build.clone().lock_owned())
        .await
        .map_err(|_| ApiError(StatusCode::SERVICE_UNAVAILABLE, "busy: another report is being built, try again".into()))
}

/// The permit of [`build_permit`]. It is an owned guard, so it can move into the blocking task.
type BuildPermit = tokio::sync::OwnedMutexGuard<()>;

/// [`blocking`] for work that holds the build permit, on the one build thread ([`build_thread`],
/// task 0508: one malloc arena for all builds). The permits move into the job and are freed when
/// it ends. A client that disconnects drops the handler, but not a running build (it cannot be
/// cancelled); if the permit stayed in the handler, the next request would start a second
/// whole-session analysis while the first still runs. A build that panics gives 500.
async fn blocking_build<T: Send + 'static>(
    st: &AppState,
    permit: BuildPermit,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiError> {
    let disk = disk_permit(st).await?;
    build_thread::run(move || {
        let _permits = (disk, permit);
        f()
    })
    .await
    .map_err(|_| internal("the build stopped before its end (a panic)"))
}

#[derive(Deserialize)]
struct LimitQuery {
    limit: Option<usize>,
}

/// Session directory for an id from the URL. Only plain names of existing sessions. `reader`: a guest
/// has its own ids (`guest_names`); a stored id is then as unknown as any other text.
fn session_dir(st: &AppState, reader: &Reader, id: &str) -> Result<PathBuf, ApiError> {
    let ok = !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('.')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if !ok {
        return Err(ApiError(StatusCode::BAD_REQUEST, "invalid session id".into()));
    }
    let dir = reader.stored_id(id).map(|stored| st.data_dir.join(stored));
    dir.filter(|d| d.join("meta.json").is_file()).ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("no session {id}")))
}

fn attachment_response(content_type: &'static str, filename: &str, body: Vec<u8>) -> Response {
    let mut r = ([(header::CONTENT_TYPE, HeaderValue::from_static(content_type))], body).into_response();
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        r.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    r
}

fn safe_slug(raw: &str, fallback: &str) -> String {
    let s: String = raw.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' }).collect();
    let trimmed = s.trim_matches('_');
    if trimmed.is_empty() { fallback.into() } else { trimmed.into() }
}
