//! Task 0843 (review 0840 r2 f3): the limit of the journal lines with the cause of a 500.

use super::guest_routes::{FREE, body, fixture, target_for};
use crate::api::guest_names::Reader;
use crate::api::{ApiResult, CauseLimit, blocking, cause::note_cause, guest_view::answer, internal};
use crate::limits::{CAUSE_LINES_MAX, CAUSE_WINDOW};
use crate::{AppState, Role};
use axum::extract::State;
use axum::routing::get;
use std::time::Duration;
use tower_service::Service;

/// H1: the route and the cause make a line; the count is of the lines left out since the last one.
#[test]
fn each_route_and_cause_has_one_line_in_the_window() {
    let limit = CauseLimit::default();
    let second = Duration::from_secs(1);
    let rows = [
        ("/a", "denied", Duration::ZERO, Some(0)),
        ("/a", "denied", second, None),
        ("/b", "denied", second, Some(0)),
        ("/a", "no space", second, Some(0)),
        ("/a", "denied", CAUSE_WINDOW - second, None),
        ("/a", "denied", CAUSE_WINDOW, Some(2)),
        ("/a", "denied", CAUSE_WINDOW + second, None),
        ("/b", "denied", CAUSE_WINDOW + second, Some(0)),
        ("/a", "denied", CAUSE_WINDOW * 3, Some(1)),
        ("/a", "denied", CAUSE_WINDOW * 5, Some(0)),
    ];
    for (i, (route, cause, at, want)) in rows.into_iter().enumerate() {
        assert_eq!(limit.line_at(route, cause, at), want, "row {i}: {route} {cause}");
    }
}

/// I3: causes without an end: each first line is written, and the table stays small. The causes that
/// it still knows stay limited.
#[test]
fn endless_causes_all_appear_and_take_bounded_memory() {
    let limit = CauseLimit::default();
    let all = CAUSE_LINES_MAX * 3;
    let at = |i: usize| Duration::from_millis(i as u64);
    for i in 0..all {
        assert_eq!(limit.line_at("/a", &format!("cause {i}"), at(i)), Some(0), "cause {i}");
        assert!(limit.len() <= CAUSE_LINES_MAX, "{} entries", limit.len());
    }
    for i in all - CAUSE_LINES_MAX..all {
        assert_eq!(limit.line_at("/a", &format!("cause {i}"), at(all)), None, "cause {i} was forgotten");
    }
}

/// H2: a guest that asks 500 times. Each answer is as before; the journal has one line, and
/// after the window one more with the count.
#[tokio::test]
async fn many_requests_of_a_guest_write_one_line_with_the_cause() {
    let f = fixture().await;
    let dir = f.state.data_dir.join(FREE).join("evidence");
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::write(&dir, "a file, not a directory").unwrap();
    let os_error = std::fs::read_dir(&dir).unwrap_err().to_string();
    let list = target_for(&f.state, "/api/sessions/{free}/evidence", Role::View).await;
    let (lines, _g) = crate::pairing_routes::log_tests::capture();
    let ask = async || assert_eq!(body(&f.state, Role::View, &list).await, (500, serde_json::json!({ "error": "internal error" })));
    let written = || lines.visible().into_iter().filter(|t| t.contains("internal error of")).collect::<Vec<_>>();
    ask().await;
    assert_eq!(written().len(), 1, "the first line comes at once: {:?}", written());
    for _ in 1..500 {
        ask().await;
    }
    let shown = written();
    assert!(shown.len() == 1 && shown[0].contains(&os_error) && !shown[0].contains("more since"), "{shown:?}");
    tokio::time::pause();
    tokio::time::advance(CAUSE_WINDOW).await;
    ask().await;
    let shown = written();
    assert!(shown.len() == 2 && shown[1].contains(&os_error) && shown[1].contains("(499 more since the last line)"), "{shown:?}");
}

/// The status code of `path` from routes that fail, behind [`note_cause`]: at once, with a panic in a
/// blocking read, and with a panic in the copy for a guest.
async fn failing(st: &AppState, path: &str) -> u16 {
    let read = async |State(st): State<AppState>| -> ApiResult { blocking(&st, || panic!("a planted panic")).await };
    let copy = async || answer(&Reader::Guest(Default::default()), || panic!("a planted panic")).await;
    let mut app = axum::Router::new()
        .route("/fails", get(async || internal("disk error")))
        .route("/read", get(read))
        .route("/copy", get(copy))
        .layer(axum::middleware::from_fn_with_state(st.clone(), note_cause))
        .with_state(st.clone());
    let req = axum::http::Request::builder().uri(path).body(axum::body::Body::empty()).unwrap();
    app.call(req).await.unwrap().status().as_u16()
}

/// Review r1 f1: a client that goes away while its request waits for the names takes no line with it:
/// the next request writes the first line of the cause.
#[tokio::test]
async fn a_client_that_disconnects_hides_no_cause() {
    let f = fixture().await;
    let (lines, _g) = crate::pairing_routes::log_tests::capture();
    let held = f.state.guest_names.hold().await;
    {
        let mut gone = std::pin::pin!(failing(&f.state, "/fails"));
        assert!(futures::poll!(gone.as_mut()).is_pending(), "the request does not wait for the names");
    }
    drop(held);
    assert_eq!(failing(&f.state, "/fails").await, 500);
    let shown = lines.visible();
    assert_eq!(shown.iter().filter(|t| t.contains("internal error of /fails: disk error")).count(), 1, "{shown:?}");
}

/// Review r1 f2: a panic of our code is one cause, whatever task it was in.
#[tokio::test]
async fn a_panic_is_one_cause() {
    let f = fixture().await;
    let (lines, _g) = crate::pairing_routes::log_tests::capture();
    for path in ["/read", "/copy"] {
        for _ in 0..50 {
            assert_eq!(failing(&f.state, path).await, 500, "{path}");
        }
        let shown: Vec<_> = lines.visible().into_iter().filter(|t| t.contains(&format!("internal error of {path}:"))).collect();
        assert!(shown.len() == 1 && shown[0].contains("(a panic)"), "{path}: {shown:?}");
    }
}
