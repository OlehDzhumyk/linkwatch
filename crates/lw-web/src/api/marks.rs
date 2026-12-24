//! The mark "bad now" (task 0428, docs/design/canary-mark-and-stats.md §1.1 and §1.2):
//! `POST /api/mark` (the owner only) and `GET /api/marks?session=<id>`. The handler checks the
//! role and the request and gives it to the one intake of the run (`lw_run::mark_intake`); it holds
//! no rule. The note goes to the owner role only.

use super::auth::{ControlOff, NO_TOKEN, control_off, require_post_auth};
use super::guest_names::Reader;
use super::report::{built_report, resolve_report_target};
use super::{ApiError, ApiResult, blocking, json_body};
use crate::model::{Mark, MarkRefusal};
use crate::session::evidence::marks::MarkRow;
use crate::{AppState, Role};
use axum::Extension;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use chrono::Utc;
use lw_run::mark_intake::{self, Refused};
use serde::{Deserialize, Serialize};

/// Largest accepted request body of `POST /api/mark` (design §1.1).
pub(crate) const MARK_BODY_LIMIT: usize = 1024;

/// `POST /api/mark`: both fields optional.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkBody {
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    ago_s: u32,
}

/// The answer of `POST /api/mark`: the recorded mark, with its note (the owner sent it).
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct MarkResponse {
    pub mark: Mark,
}

/// `GET /api/marks`: the rows of the report; the note for the owner only.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct MarksResponse {
    pub session: String,
    pub marks: Vec<MarkRow>,
}

#[derive(Deserialize)]
pub(super) struct MarksQuery {
    session: Option<String>,
}

fn refusal(r: Refused) -> ApiError {
    let (code, text) = match r {
        Refused::NotRunning => (StatusCode::SERVICE_UNAVAILABLE, "linkwatch is not running".to_owned()),
        Refused::Input(MarkRefusal::TooSoon(id)) => (StatusCode::TOO_MANY_REQUESTS, format!("one mark per 10 s; the mark {id} is it")),
        Refused::Input(MarkRefusal::NoteTooLong) => (StatusCode::BAD_REQUEST, "the note is longer than 200 characters".to_owned()),
        Refused::Input(MarkRefusal::AgoTooLarge) => (StatusCode::BAD_REQUEST, "ago_s is more than 3600".to_owned()),
        Refused::Input(MarkRefusal::NewerVersion) => (StatusCode::BAD_REQUEST, "newer request format".to_owned()),
    };
    ApiError(code, text)
}

/// Records one mark. Needs the owner (a guest never reaches here: the guard refuses its POST, and
/// this handler refuses it too), the token, JSON and the same origin.
pub(super) async fn mark_post(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    if let Some(r) = control_off(&st, role).filter(|o| *o != ControlOff::Unavailable) {
        return Err(ApiError(StatusCode::FORBIDDEN, r.reason().into()));
    }
    require_post_auth(&st, &headers, NO_TOKEN)?;
    let req: MarkBody = serde_json::from_slice(&body).map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("invalid request: {e}")))?;
    let now = Utc::now();
    let request = mark_intake::web_request(req.note, req.ago_s, now);
    let mark = mark_intake::desk().accept(&request, crate::model::MarkSource::Web, now).map_err(refusal)?;
    Ok(json_body(&MarkResponse { mark }))
}

/// The marks of a session with what linkwatch saw at each; the owner also gets the notes.
pub(super) async fn marks_get(State(st): State<AppState>, Extension(role): Extension<Role>, Query(q): Query<MarksQuery>) -> ApiResult {
    let reader = Reader::of(&st, role).await;
    let (built, _) = built_report(&st, &reader, q.session.clone()).await?;
    let mut rows = built.response.marks.clone().unwrap_or_default();
    let (id, dir) = resolve_report_target(&st, &reader, q.session)?;
    if let (Role::Owner, Some(dir)) = (role, dir) {
        // The kept facts of the running session: no full read of its events per request (review 0428 r1 f2).
        let notes = blocking(&st, move || super::report::running_marks().marks(&dir)).await?;
        for r in &mut rows {
            r.note = notes.iter().find(|m| m.id == r.id).and_then(|m| m.note.clone());
        }
    }
    // Task 0540 f3: the incident, the line and its words name the path (`wlx...`) and can hold an address.
    let of = reader.clone();
    let body = move || super::guest_view::json_for(&MarksResponse { session: of.session_id(&id).into_owned(), marks: rows }, &of);
    Ok(super::guest_view::answer(&reader, body).await)
}
