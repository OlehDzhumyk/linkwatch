//! Tests of the site tab (`api/site.rs`): the map and the measurement plan.

use crate::api::index::IndexedSession;
use crate::api::site::{PlanStatus, build_plan};
use crate::demo::{demo_summary, write_session};
use crate::live::Live;
use crate::model::SessionMeta;
use crate::site::Site;
use crate::test_util::*;
use std::sync::Arc;

#[tokio::test]
async fn site_endpoint_marks_current_point() {
    let d = tempfile::tempdir().unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/site.toml");
    let site = Arc::new(Site::load(&path).unwrap());
    let live = Live::new();
    live.update(|s| {
        s.session = Some(SessionMeta {
            v: 1,
            session: "x".into(),
            started: chrono::Utc::now(),
            host: "h".into(),
            version: "0".into(),
            point: Some("B2/F3/K".into()),
            label: None,
            note: None,
            config: serde_json::json!({}),
            host_id: None,
            tz_offset_s: None,
            clock_synced: None,
            network: None,
            targets: Vec::new(),
            signals: None,
            adapters: Vec::new(),
        })
    });
    let (addr, stop) = start(live, d.path().to_path_buf(), Some(site)).await;
    let v = json(&get(addr, "/api/site").await.1);
    assert_eq!(v["current_point"], "B2/F3/K");
    assert_eq!(v["buildings"][1]["name"], "Block B");
    let _ = stop.send(());
}

#[tokio::test]
async fn plan_progress_with_site() {
    let d = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let h = chrono::TimeDelta::hours;
    // B1/F2/K: 5 h + 4 h of 8 h planned -> done; availability weighted by duration.
    write_session(d.path(), &meta_at("k1", Some("B1/F2/K"), now - h(30)), now - h(25), Some(demo_summary(99.0, "x", 10)));
    write_session(d.path(), &meta_at("k2", Some("B1/F2/K"), now - h(20)), now - h(16), Some(demo_summary(100.0, "all_ok", 0)));
    // B1/F2/R1: 2 h of 6 h -> partial; a tiny session does not count.
    write_session(d.path(), &meta_at("r1", Some("B1/F2/R1"), now - h(10)), now - h(8), None);
    write_session(d.path(), &meta_at("r1t", Some("B1/F2/R1"), now - h(7)), now - h(7) + chrono::TimeDelta::seconds(30), None);
    // A point that is not planned.
    write_session(d.path(), &meta_at("u", Some("B2/F1/R2"), now - h(6)), now - h(5), None);
    // Running session at B1/F2/R3 (8 h planned): active.
    write_session(d.path(), &meta_at("cur", Some("B1/F2/R3"), now - h(1)), now, None);
    let live = Live::new();
    live.update(|s| s.session = Some(meta_at("cur", Some("B1/F2/R3"), now - h(1))));
    let (addr, stop) = start(live, d.path().to_path_buf(), Some(example_site())).await;
    let v = json(&get(addr, "/api/plan").await.1);
    assert_eq!(v["site"], true);
    assert_eq!(v["current_point"], "B1/F2/R3");
    let items = v["items"].as_array().unwrap();
    let pts: Vec<&str> = items.iter().map(|i| i["point"].as_str().unwrap()).collect();
    assert_eq!(pts, ["B1/F2/R3", "B1/F2/K", "B1/F2/R1", "B2/F1/R2"]);
    let r3 = &items[0];
    assert_eq!((r3["status"].as_str(), r3["planned"].as_bool(), r3["sessions"].as_u64()), (Some("active"), Some(true), Some(1)));
    assert!((r3["measured_s"].as_f64().unwrap() - 3600.0).abs() < 5.0);
    assert_eq!(r3["name"], "Bedroom 3");
    assert_eq!(r3["building_name"], "Block A");
    assert_eq!(r3["unit_label"], "Flat 2");
    assert_eq!(r3["floor"], 0);
    assert_eq!(r3["target_s"], 8.0 * 3600.0);
    assert_eq!(r3["note"], "Bedroom far from the router");
    let k = &items[1];
    assert_eq!((k["status"].as_str(), k["sessions"].as_u64()), (Some("done"), Some(2)));
    assert_eq!(k["measured_s"], 9.0 * 3600.0);
    let avail = k["availability_pct"].as_f64().unwrap();
    assert!((avail - (99.0 * 5.0 + 100.0 * 4.0) / 9.0).abs() < 1e-9, "{avail}");
    assert!((k["drops_per_h"].as_f64().unwrap() - 5.0 / 9.0).abs() < 1e-9);
    assert_eq!(k["last_session"], "k2");
    let r1 = &items[2];
    assert_eq!((r1["status"].as_str(), r1["sessions"].as_u64()), (Some("partial"), Some(1)));
    assert_eq!(r1["measured_s"], 2.0 * 3600.0);
    assert!(r1["availability_pct"].is_null());
    let u = &items[3];
    assert_eq!((u["planned"].as_bool(), u["status"].as_str()), (Some(false), Some("partial")));
    assert!(u["target_s"].is_null());
    assert_eq!(u["name"], "Bedroom 2");
    let _ = stop.send(());
}

#[test]
fn plan_status_todo_and_done_at_target() {
    let site = example_site();
    let now = chrono::Utc::now();
    let s = |id: &str, point: &str, hours: f64| {
        Arc::new(IndexedSession {
            id: id.into(),
            started: now - chrono::TimeDelta::hours(30),
            host: "h".into(),
            version: "0".into(),
            point: Some(point.into()),
            label: None,
            note: None,
            last_seen: Some(now - chrono::TimeDelta::hours(30) + chrono::TimeDelta::seconds((hours * 3600.0) as i64)),
            summary: None,
        })
    };
    // Exactly the target counts as done; nothing measured is todo; no current session.
    let items = build_plan(Some(&site), &[s("a", "B1/F2/R1", 6.0)], &Default::default(), None, now);
    let by = |p: &str| items.iter().find(|i| i.point == p).unwrap().status;
    assert_eq!(by("B1/F2/R1"), PlanStatus::Done);
    assert_eq!(by("B1/F2/K"), PlanStatus::Todo);
    assert_eq!(items.len(), 3);
}

#[tokio::test]
async fn plan_without_site_lists_measured_points() {
    let d = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let h = chrono::TimeDelta::hours;
    write_session(d.path(), &meta_at("a", Some("Living room"), now - h(9)), now - h(6), None);
    write_session(d.path(), &meta_at("b", None, now - h(5)), now - h(4), None);
    let live = Live::new();
    live.update(|s| s.session = Some(meta_at("cur", Some("Hall"), now)));
    let (addr, stop) = start(live, d.path().to_path_buf(), None).await;
    let v = json(&get(addr, "/api/plan").await.1);
    assert_eq!(v["site"], false);
    let items = v["items"].as_array().unwrap();
    let pts: Vec<&str> = items.iter().map(|i| i["point"].as_str().unwrap()).collect();
    // The running point is listed even before it has a session directory.
    assert_eq!(pts, ["Hall", "Living room"]);
    let lr = &items[1];
    assert_eq!(lr["name"], "Living room");
    assert_eq!(lr["planned"], false);
    assert_eq!(lr["status"], "partial");
    assert_eq!(lr["measured_s"], 3.0 * 3600.0);
    assert!(lr["building"].is_null());
    assert_eq!(items[0]["status"], "active");
    let _ = stop.send(());
}

/// Task 0261 follow-up: the plan gives the availability of the report of a session, as the session
/// list does, and falls back to `summary.json` without one. A report with no measured path gives
/// no number (never the 100 of the summary).
#[test]
fn the_plan_reads_the_availability_of_the_report_before_the_summary() {
    use crate::api::index::ListedNumbers;
    let site = example_site();
    let now = chrono::Utc::now();
    let s = |id: &str, point: &str, summary_pct: f64| {
        Arc::new(IndexedSession {
            id: id.into(),
            started: now - chrono::TimeDelta::hours(30),
            host: "h".into(),
            version: "0".into(),
            point: Some(point.into()),
            label: None,
            note: None,
            last_seen: Some(now - chrono::TimeDelta::hours(30) + chrono::TimeDelta::hours(2)),
            summary: Some(serde_json::json!({"availability_pct": summary_pct})),
        })
    };
    let numbers = |pct| ListedNumbers { pct, measured_pct: None };
    // (reports by session id, sessions, the plan availability of B1/F2/R1)
    let rows = [
        ("no report: the summary", vec![], vec![s("a", "B1/F2/R1", 99.0)], Some(99.0)),
        ("a report: its number", vec![("a", numbers(Some(90.0)))], vec![s("a", "B1/F2/R1", 99.0)], Some(90.0)),
        ("a report with no measured path: no number", vec![("a", numbers(None))], vec![s("a", "B1/F2/R1", 100.0)], None),
        (
            "two sessions of 2 h: one report, one summary",
            vec![("a", numbers(Some(90.0)))],
            vec![s("a", "B1/F2/R1", 99.0), s("b", "B1/F2/R1", 100.0)],
            Some(95.0),
        ),
    ];
    for (name, reports, sessions, want) in rows {
        let reports = reports.into_iter().map(|(id, n)| (id.to_string(), n)).collect();
        let items = build_plan(Some(&site), &sessions, &reports, None, now);
        let got = items.iter().find(|i| i.point == "B1/F2/R1").unwrap().availability_pct;
        assert_eq!(got, want, "{name}");
    }
}
