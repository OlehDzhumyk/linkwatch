//! Task 0843 (review 0840 r2 f3): the limit of the journal lines with the cause of a 500.

use super::guest_routes::{FREE, body, fixture, target_for};
use crate::Role;
use crate::api::CauseLimit;
use crate::limits::{CAUSE_LINES_MAX, CAUSE_WINDOW};
use std::time::Duration;
use tokio::time::Instant;

/// H1: the route and the cause make a line; the count is of the lines left out since the last one.
#[test]
fn each_route_and_cause_has_one_line_in_the_window() {
    let (limit, start) = (CauseLimit::default(), Instant::now());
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
        assert_eq!(limit.line(route, cause, start + at), want, "row {i}: {route} {cause}");
    }
}

/// I3: causes without an end: each first line is written, and the table stays small. The causes that
/// it still knows stay limited.
#[test]
fn endless_causes_all_appear_and_take_bounded_memory() {
    let (limit, start) = (CauseLimit::default(), Instant::now());
    let all = CAUSE_LINES_MAX * 3;
    let at = |i: usize| start + Duration::from_millis(i as u64);
    for i in 0..all {
        assert_eq!(limit.line("/a", &format!("cause {i}"), at(i)), Some(0), "cause {i}");
        assert!(limit.len() <= CAUSE_LINES_MAX, "{} entries", limit.len());
    }
    for i in all - CAUSE_LINES_MAX..all {
        assert_eq!(limit.line("/a", &format!("cause {i}"), at(all)), None, "cause {i} was forgotten");
    }
}

/// H2: a guest that asks 500 times. Each answer is as before; the journal has one line for the route and
/// one for another route, and after the window one more with the count.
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
