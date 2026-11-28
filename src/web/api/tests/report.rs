//! Tests of the report tab (`api/report.rs`): export, compare and the live report cache.

use crate::live::Live;
use crate::web::api::report::{REPORT_FRESH, ReportCache, ReportResponse};
use crate::web::demo::write_session;
use crate::web::test_util::*;
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn report_export_and_compare_endpoints() {
    let d = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let h = chrono::TimeDelta::hours;
    write_session(d.path(), &meta_at("s1", Some("Room 1"), now - h(8)), now - h(6), None);
    write_session(d.path(), &meta_at("s2", Some("Room 2"), now - h(4)), now - h(2), None);
    let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;

    let raw_md = raw(addr, &format!("GET /api/report/export?session=s1&format=md HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n")).await;
    assert!(raw_md.starts_with("HTTP/1.1 200"), "{raw_md}");
    assert!(raw_md.contains("filename=\"linkwatch-s1.md\""), "{raw_md}");
    assert!(raw_md.contains("# linkwatch"), "{raw_md}");

    let (c, body_json) = get(addr, "/api/report/export?session=s1&format=json").await;
    assert_eq!(c, 200, "{body_json}");
    assert!(json(&body_json)["ifaces"].is_array(), "{body_json}");

    assert_eq!(get(addr, "/api/compare?sessions=s1").await.0, 400);

    let (c, cmp_json) = get(addr, "/api/compare?sessions=s1,s2").await;
    assert_eq!(c, 200, "{cmp_json}");
    assert!(json(&cmp_json)["sessions"].as_array().is_some(), "{cmp_json}");

    let (c, cmp_md) = get(addr, "/api/compare?sessions=s1,s2&format=md").await;
    assert_eq!(c, 200, "{cmp_md}");
    assert!(cmp_md.contains("# linkwatch comparison report"), "{cmp_md}");
    let _ = stop.send(());
}

#[test]
fn live_report_is_reused_for_five_minutes() {
    let rep = Arc::new(ReportResponse {
        session: "s".into(),
        from: None,
        to: None,
        hours: 0.0,
        verdict: None,
        verdict_summary: String::new(),
        verdict_code: String::new(),
        verdict_args: Default::default(),
        network_incidents: 0,
        load_incidents: 0,
        observer_incidents: 0,
        ifaces: Vec::new(),
        episodes: Vec::new(),
        findings: Vec::new(),
        patterns: Vec::new(),
        observer_findings: Vec::new(),
        observer_trust: Default::default(),
        session_blinds: Vec::new(),
        router: None,
        lan: None,
    });
    assert_eq!(REPORT_FRESH, Duration::from_secs(300));
    let mut c = ReportCache::default();
    assert!(c.get_fresh("k").is_none());
    c.put_fresh("k".into(), rep);
    c.age_fresh("k", Duration::from_secs(299));
    assert!(c.get_fresh("k").is_some(), "reused inside the window");
    c.age_fresh("k", Duration::from_secs(301));
    assert!(c.get_fresh("k").is_none(), "rebuilt after the window");
}
