//! `GET /api/live`: every envelope from the live feed as server-sent events. The stream ends at
//! shutdown, at an owner token change, and when its key, its old cookie or the access without a key no longer
//! counts (ADR 0017, tasks 0566, 0576).

use super::ApiError;
use super::guest_names::Reader;
use crate::AppState;
use crate::caller::{Caller, signed_out};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures::{Stream as FStream, StreamExt};
use std::convert::Infallible;
use tokio_stream::wrappers::{BroadcastStream, WatchStream};

/// Server-sent events: every envelope from the live feed as JSON `data`.
/// A client that falls behind gets an `event: lagged` and continues with newer records. An owner gets an
/// `event: control` when a switch with an undo waits, starts or ends (task 0573): the page then reads
/// `GET /api/control`.
pub(super) async fn live_sse(
    State(st): State<AppState>,
    axum::Extension(caller): axum::Extension<Caller>,
    axum::Extension(role): axum::Extension<crate::Role>,
) -> Result<Sse<impl FStream<Item = Result<Event, Infallible>>>, ApiError> {
    let busy = || ApiError(StatusCode::SERVICE_UNAVAILABLE, "too many live clients".into());
    // Should 6: a reader that is not the owner also needs a guest slot, so the owner keeps
    // `LIVE_OWNER_SLOTS` free.
    // Everyone on the home network is no owner here (task 0576): they must not take the last places.
    let guest_permit =
        if role.owner() && !caller.keyless() { None } else { Some(st.sse_guest.clone().try_acquire_owned().map_err(|_| busy())?) };
    let permit = (st.sse.clone().try_acquire_owned().map_err(|_| busy())?, guest_permit);
    let rx = st.live.feed.subscribe();
    let (mut stop, tokens) = (st.stop.clone(), st.tokens.clone());
    let revoked = signed_out(st.clone(), caller);
    let switches = WatchStream::from_changes(st.switches.changes())
        .filter_map(move |()| async move { role.owner().then(|| Ok(Event::default().event("control").data("{}"))) });
    let feed = BroadcastStream::new(rx).then(move |r| {
        let st = st.clone();
        async move { (r, Reader::of(&st, role).await) }
    });
    let feed = feed.filter_map(move |(r, reader)| async move {
        match r {
            // Task 0483 f1: no hop address of a `path_trace` event for a reader that is not the owner.
            // Task 0527: a MAC-form interface name goes out as its alias.
            Ok(env) => super::guest_view::feed_event(&env, &reader).map(Ok),
            Err(_) => Some(Ok(Event::default().event("lagged").data("{}"))),
        }
    });
    let stream = futures::stream::select(feed, switches)
        // Ends at shutdown, at a token change (spec §6), and when the key is revoked (ADR 0017).
        .take_until(async move {
            tokio::select! { _ = stop.wait_for(|v| *v) => {}, () = tokens.changed() => {}, () = revoked => {} }
        })
        // The permits live as long as the stream.
        .map(move |e| {
            let _ = &permit;
            e
        });
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}
