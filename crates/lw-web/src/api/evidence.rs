//! Evidence panel of the Sessions tab (ADR 0018 D6, task 0427 part b): the bundle list of a session
//! and one bundle, from the one loader (`lw_session::evidence`). The read rule of the report
//! routes; only an `Owner` request writes the `read/<key>` mark (D6 rule 2). A reader that is not the
//! owner gets the form rule of `guest_view` on the body: a bundle of an older writer can hold an
//! address that a newer one writes as a role (task 0491), and an interface name made from a MAC
//! that a newer one writes as its alias (review 0491 r1 f3).

use super::guest_names::Reader;
use super::guest_view::{answer, evidence_for};
use super::{ApiError, ApiResult, blocking, internal, session_dir};
use crate::session::evidence::{self, EvidenceListBody, EvidenceViewBody, Marked};
use crate::{AppState, Role};
use axum::Extension;
use axum::extract::{Path as UrlPath, State};
use axum::http::StatusCode;

/// `GET /api/sessions/{id}/evidence`: the entries, oldest first. A newer index is no error.
pub(super) async fn evidence_list(State(st): State<AppState>, Extension(role): Extension<Role>, UrlPath(id): UrlPath<String>) -> ApiResult {
    let reader = Reader::of(&st, role).await;
    let dir = session_dir(&st, &reader, &id)?;
    let list = blocking(&st, move || evidence::list(&dir)).await?.map_err(internal)?;
    let of = reader.clone();
    Ok(answer(&reader, move || evidence_for(&EvidenceListBody::of(&list), &of)).await)
}

/// `GET /api/sessions/{id}/evidence/{key}`: one bundle with its entry. 404 for a key that is not a
/// bundle key (`/`, `..`) or not in the index.
pub(super) async fn evidence_one(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    UrlPath((id, key)): UrlPath<(String, String)>,
) -> ApiResult {
    let not_found = || ApiError(StatusCode::NOT_FOUND, "no such evidence bundle".into());
    if !evidence::valid_key(&key) {
        return Err(not_found());
    }
    let reader = Reader::of(&st, role).await;
    let dir = session_dir(&st, &reader, &id)?;
    let owner = role.owner();
    let view = blocking(&st, move || {
        let Some(mut v) = evidence::one(&dir, &key)? else { return Ok(None) };
        // Review 0427b r1 f3: a read never depends on a write; a failed mark is a log line.
        if owner {
            match evidence::mark_read(&dir, &v, true) {
                Ok(Marked::Written) => v.item.read = true,
                Ok(_) => {}
                Err(e) => tracing::warn!(key = %key, error = %e, "evidence read mark not written"),
            }
        }
        Ok::<_, std::io::Error>(Some(v))
    })
    .await?
    .map_err(internal)?;
    let v = view.ok_or_else(not_found)?;
    let of = reader.clone();
    Ok(answer(&reader, move || evidence_for(&EvidenceViewBody::of(&v), &of)).await)
}
