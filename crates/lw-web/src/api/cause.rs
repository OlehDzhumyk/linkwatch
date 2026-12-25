//! The cause of an internal error (task 0840, review r1 f4). Its text can hold the path of a session
//! directory, and that name holds the point. So a guest reads no cause, and the journal of the host
//! gets it for every reader, with the rule of `store::session_id` for journal lines.
//!
//! A guest can ask a route that fails as often as it wants, so [`CauseLimit`] bounds the lines (task 0843).

use super::guest_names::GuestNames;
use super::guest_words::map_ids;
use crate::limits::{CAUSE_LINES_MAX, CAUSE_WINDOW};
use crate::store::session_id;
use crate::{AppState, Role};
use axum::extract::{MatchedPath, Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tokio::time::Instant;

/// The text of a 500, for [`note_cause`]. `ApiError` puts it in the extensions of its response.
#[derive(Clone)]
pub(super) struct Cause(pub String);

/// One journal line for each route and cause in [`CAUSE_WINDOW`]. The next line of the same cause after
/// this time has the count of the lines that were left out. `lw_run::log::Repeats` is no fit: it counts the
/// failed polls of a path until a good one, and has no time.
pub(crate) struct CauseLimit {
    epoch: Instant,
    /// Random keys of the hash, new for each process.
    keys: RandomState,
    /// By the hash of the route and the cause, so the length of a cause takes no memory.
    lines: Mutex<HashMap<u64, Line>>,
}

/// The last written line of one route and cause.
struct Line {
    /// Time since the start of the server.
    at: Duration,
    left_out: u64,
}

impl Default for CauseLimit {
    fn default() -> Self {
        Self { epoch: Instant::now(), keys: RandomState::new(), lines: Mutex::default() }
    }
}

impl CauseLimit {
    /// Whether the line of `cause` is written `now` (time since the server start): the count of the lines
    /// left out before it, or `None` when this one is left out too. The first line of a cause is always
    /// written: a full table forgets the oldest line, with its count.
    pub(super) fn line_at(&self, route: &str, cause: &str, now: Duration) -> Option<u64> {
        let key = self.keys.hash_one((route, cause));
        let mut lines = self.lines.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(l) = lines.get_mut(&key).filter(|l| now.saturating_sub(l.at) < CAUSE_WINDOW) {
            l.left_out += 1;
            return None;
        }
        if !lines.contains_key(&key) && lines.len() >= CAUSE_LINES_MAX {
            let oldest = lines.iter().min_by_key(|(_, l)| l.at).map(|(k, _)| *k);
            oldest.and_then(|k| lines.remove(&k));
        }
        Some(lines.insert(key, Line { at: now, left_out: 0 }).map_or(0, |l| l.left_out))
    }

    /// [`Self::line_at`] now.
    fn line(&self, route: &str, cause: &str) -> Option<u64> {
        self.line_at(route, cause, self.epoch.elapsed())
    }

    /// The number of lines in the table.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.lines.lock().unwrap().len()
    }
}

/// Writes the cause of a 500 to the journal, within [`CauseLimit`]; a reader that is not the owner then
/// gets "internal error".
pub(super) async fn note_cause(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let owner = req.extensions().get::<Role>().is_some_and(|r| r.owner());
    // The route as the table writes it: the path of a request is text of the reader.
    let route = req.extensions().get::<MatchedPath>().map(|p| p.as_str().to_string()).unwrap_or_default();
    let resp = next.run(req).await;
    if resp.status() != StatusCode::INTERNAL_SERVER_ERROR {
        return resp;
    }
    let cause = resp.extensions().get::<Cause>().map_or("not known", |c| c.0.as_str());
    // Before the limit counts the line: a client that goes away in this wait drops the request here. No
    // `await` between the count and the line, or a line that nobody wrote hides the next ones.
    let names = st.guest_names.get(&st).await;
    if let Some(left_out) = st.causes.line(&route, cause) {
        let more = if left_out > 0 { format!(" ({left_out} more since the last line)") } else { String::new() };
        tracing::warn!("web: internal error of {route}: {}{more}", journal_text(&st.data_dir, cause, &names));
    }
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
