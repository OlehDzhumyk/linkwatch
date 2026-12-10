//! Tests of the evidence level (`api/level.rs`, task 0431): the owner sets and ends `deep`; a
//! guest, open view and a server without a token cannot.

use crate::test_util::*;
use crate::{AppState, Role, WebRouterOpts};
use axum::Extension;
use axum::extract::State;

fn asked(d: &std::path::Path) -> Option<String> {
    lw_run::level_task::read_runtime(d)
}

#[tokio::test]
async fn the_owner_sets_and_ends_deep_and_a_wrong_request_writes_nothing() {
    let (addr, d, _) = start_control(None, Some(TOK)).await;
    let url = "/api/level";
    let v = json(&get_auth(addr, url).await.1);
    assert_eq!((v["can_set"].clone(), v["max_hours"].clone(), v["default_hours"].clone()), (true.into(), 72.into(), 48.into()));
    assert_eq!(v["command_diagnose"], "sudo linkwatch level diagnose");
    assert_eq!(v["command_restart"], "sudo systemctl daemon-reload && sudo systemctl restart linkwatch");
    assert_eq!(v["asked_until"], serde_json::Value::Null);

    assert_eq!(post(addr, url, &[JSON], r#"{"hours":2}"#).await.0, 401, "no token");
    assert_eq!(post(addr, url, &[AUTH, JSON, "Origin: http://evil.example.com"], r#"{"hours":2}"#).await.0, 403);
    for bad in [r#"{"hours":0}"#, r#"{"hours":73}"#, r#"{"hours":2,"off":true}"#, r#"{}"#, r#"{"hours":2,"x":1}"#, r#"{"off":false}"#] {
        assert_eq!(post(addr, url, &[AUTH, JSON], bad).await.0, 400, "{bad}");
    }
    let big = format!(r#"{{"hours":2,"pad":"{}"}}"#, "x".repeat(300));
    assert_eq!(post(addr, url, &[AUTH, JSON], &big).await.0, 413, "body limit 256 B");
    assert!(asked(d.path()).is_none(), "a refused request writes nothing");

    let (c, body) = post(addr, url, &[AUTH, JSON], r#"{"hours":2}"#).await;
    assert_eq!(c, 200, "{body}");
    assert!(json(&body)["asked_until"].is_string(), "{body}");
    assert!(asked(d.path()).unwrap().contains(r#""set_by":"web""#));
    let (c, body) = post(addr, url, &[AUTH, JSON], r#"{"off":true}"#).await;
    assert_eq!(c, 200, "{body}");
    assert!(asked(d.path()).is_none());
}

#[tokio::test]
async fn without_a_token_nobody_sets_deep() {
    let (addr, d, _) = start_control(None, None).await;
    let v = json(&get(addr, "/api/level").await.1);
    assert_eq!(v["can_set"], false);
    assert_eq!(post(addr, "/api/level", &[JSON], r#"{"hours":2}"#).await.0, 403);
    assert!(asked(d.path()).is_none());
}

/// A guest (`View`) and an open-view reader get 403 from the handler too, not only from the guard.
#[tokio::test]
async fn a_guest_and_an_open_view_reader_cannot_set_deep() {
    let d = tempfile::tempdir().unwrap();
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let opts = WebRouterOpts { open_view: true, ..Default::default() };
    let st = AppState::new(crate::live::Live::new(), d.path().to_path_buf(), None, Some(TOK.into()), None, opts, rx);
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("content-type", "application/json".parse().unwrap());
    for role in [Role::View, Role::Anonymous] {
        let body = axum::body::Bytes::from_static(br#"{"hours":2}"#);
        let res = crate::api::level::level_post(State(st.clone()), Extension(role), headers.clone(), body).await;
        assert_eq!(res.err().map(|e| e.0), Some(axum::http::StatusCode::FORBIDDEN), "{role:?}");
    }
    assert!(asked(d.path()).is_none());
}
