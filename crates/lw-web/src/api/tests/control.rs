//! Tests of the control tab (`api/control.rs`): token, rate limit and the session switch.

use crate::demo::write_session;
use crate::test_util::*;

#[tokio::test]
async fn control_is_off_without_token() {
    let (addr, _d, count) = start_control(None, None).await;
    let v = json(&get(addr, "/api/control").await.1);
    assert_eq!(v["enabled"], false);
    assert_eq!(v["reason"], "set [web] token to enable control");
    assert_eq!(v["off"], "no_token", "the UI words the case from this code");
    assert_eq!(v["point"], "B1/F2/R3");
    assert_eq!(v["site"], false);
    let (c, body) = post(addr, "/api/control/session", &[JSON], r#"{"point":"Hall"}"#).await;
    assert_eq!(c, 403, "{body}");
    assert!(json(&body)["error"].as_str().unwrap().contains("token"));
    assert_eq!(switches(&count), 0);
}

#[tokio::test]
async fn control_post_rules() {
    let (addr, _d, count) = start_control(Some(example_site()), Some(TOK)).await;
    let v = json(&get_auth(addr, "/api/control").await.1);
    assert_eq!(v["enabled"], true);
    assert!(v.get("reason").is_none());
    assert!(v.get("off").is_none());
    assert_eq!(v["site"], true);
    assert_eq!(v["min_interval_s"], 10);

    let ok = r#"{"point":"B1/F2/K","label":"night 4","note":"door open"}"#;
    let url = "/api/control/session";
    for (url, ok) in [(url, ok), ("/api/control/cancel", r#"{"id":1}"#)] {
        // Not authenticated: the token middleware refuses.
        assert_eq!(post(addr, url, &[JSON], ok).await.0, 401, "{url}");
        // Not JSON.
        for kind in ["Content-Type: text/plain", "Content-Type: application/x-www-form-urlencoded", "X-None: 1"] {
            assert_eq!(post(addr, url, &[AUTH, kind], ok).await.0, 415, "{url}: {kind}");
        }
        assert_eq!(post(addr, url, &[AUTH, JSON], "not json").await.0, 400, "{url}");
        // Cross-origin.
        for from in ["Origin: http://evil.example.com", "Origin: null", "Sec-Fetch-Site: cross-site"] {
            assert_eq!(post(addr, url, &[AUTH, JSON, from], ok).await.0, 403, "{url}: {from}");
        }
        // Too large, but else right.
        let big = format!("{ok}{}", " ".repeat(5000));
        assert_eq!(post(addr, url, &[AUTH, JSON], &big).await.0, 413, "{url}");
    }
    // Unknown point, unknown field, control characters.
    let (c, body) = post(addr, url, &[AUTH, JSON], r#"{"point":"B9/F1/R1"}"#).await;
    assert_eq!(c, 400);
    assert!(json(&body)["error"].as_str().unwrap().contains("not defined"), "{body}");
    assert_eq!(post(addr, url, &[AUTH, JSON], r#"{"point":"B1/F2/K","x":1}"#).await.0, 400);
    assert_eq!(post(addr, url, &[AUTH, JSON], r#"{"label":"a\u0007b"}"#).await.0, 400);
    assert_eq!(switches(&count), 0);

    // Same origin: accepted.
    let same = format!("Origin: http://{addr}");
    let (c, body) = post(addr, url, &[AUTH, JSON, &same], ok).await;
    assert_eq!(c, 200, "{body}");
    assert_eq!(json(&body)["session"], "new-1-B1_F2_K");
    // Rate limit: the next switch within 10 s is refused.
    let r = raw(
        addr,
        &format!("POST {url} HTTP/1.1\r\nHost: {addr}\r\n{AUTH}\r\n{JSON}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"),
    )
    .await;
    assert!(r.starts_with("HTTP/1.1 429"), "{r}");
    assert!(r.to_ascii_lowercase().contains("retry-after:"), "{r}");
    assert_eq!(switches(&count), 1);
}

#[tokio::test]
async fn control_without_site_takes_free_text_points() {
    let (addr, d, _count) = start_control(None, Some(TOK)).await;
    let now = chrono::Utc::now();
    write_session(d.path(), &meta_at("old", Some("Office desk"), now - chrono::TimeDelta::hours(2)), now, None);
    let v = json(&get_auth(addr, "/api/control").await.1);
    assert_eq!(v["site"], false);
    assert_eq!(v["enabled"], true);
    assert_eq!(v["known_points"], serde_json::json!(["B1/F2/R3", "Office desk"]));
    let url = "/api/control/session";
    let (c, body) = post(addr, url, &[AUTH, JSON], r#"{"point":"x<script>"}"#).await;
    assert_eq!(c, 400, "{body}");
    let long = format!(r#"{{"point":"{}"}}"#, "p".repeat(65));
    assert_eq!(post(addr, url, &[AUTH, JSON], &long).await.0, 400);
    let (c, body) = post(addr, url, &[AUTH, JSON], r#"{"point":" Living room "}"#).await;
    assert_eq!(c, 200, "{body}");
    assert_eq!(json(&body)["session"], "new-1-Living_room");
}
