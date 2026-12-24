//! The cause of an internal error (task 0840, review r1 f4). Its text can hold the path of a session
//! directory, and that name holds the point. So a guest reads no cause, and the journal of the host
//! gets it for every reader, with the rule of `store::session_id` for journal lines.

use super::guest_names::GuestNames;
use super::guest_words::map_ids;
use crate::store::session_id;
use crate::{AppState, Role};
use axum::extract::{MatchedPath, Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::path::Path;

/// The text of a 500, for [`note_cause`]. `ApiError` puts it in the extensions of its response.
#[derive(Clone)]
pub(super) struct Cause(pub String);

/// Writes the cause of each 500 to the journal; a reader that is not the owner then gets "internal error".
pub(super) async fn note_cause(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let owner = req.extensions().get::<Role>().is_some_and(|r| r.owner());
    // The route as the table writes it: the path of a request is text of the reader.
    let route = req.extensions().get::<MatchedPath>().map(|p| p.as_str().to_string()).unwrap_or_default();
    let resp = next.run(req).await;
    if resp.status() != StatusCode::INTERNAL_SERVER_ERROR {
        return resp;
    }
    let cause = resp.extensions().get::<Cause>().map_or("not known", |c| c.0.as_str());
    let names = st.guest_names.get(&st).await;
    tracing::warn!("web: internal error of {route}: {}", journal_text(&st.data_dir, cause, &names));
    if owner { resp } else { super::internal("internal error").into_response() }
}

/// `cause` as a journal line may show it: no data directory, no point, no name of a place.
pub(super) fn journal_text(data_dir: &Path, cause: &str, names: &GuestNames) -> String {
    // Any file in the data directory: `journal_error` cuts the directories above it.
    let text = session_id::journal_error(&data_dir.join("-"), &cause.replace(['\n', '\r'], " "));
    let text = map_ids(&text, |id, _| Some(session_id::stamp_of(id)));
    let text = names.hide_words(&text);
    // The directory of a session that a person named, when the names do not know it.
    let mut parts = text.split("<dir>/");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let (name, rest) = part.split_at(part.find(['/', ':', '"', '\'', '`', ' ']).unwrap_or(part.len()));
        let stamp = session_id::stamp_of(name) == name && super::guest_words::stamp_at(name).is_some();
        let person = !stamp && !name.is_empty() && (rest.starts_with('/') || data_dir.join(name).is_dir());
        out = out + "<dir>/" + if person { "<dir>" } else { name } + rest;
    }
    out
}
