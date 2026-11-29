//! Tests of the report tab (`api/report.rs`): export, compare, the live report cache and the
//! incremental report of the running session.

use crate::live::Live;
use crate::analyze::Report;
use crate::model::Verdict;
use crate::web::api::report::{REPORT_FRESH, analyze_session_raw, build_report};
use crate::web::api::{ReportCache, RunningSession};
use crate::web::demo::write_session;
use crate::model::{EventKind, HostAlertKind, IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Record, Sample};
use crate::store::synth::{self, SynthSession};
use crate::web::test_util::*;
use chrono::{DateTime, Duration as TimeDelta, TimeZone, Utc};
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
fn live_report_is_reused_for_one_minute() {
    let rep = Arc::new(build_report(Report::default(), "s".into(), None));
    assert_eq!(REPORT_FRESH, Duration::from_secs(60));
    let mut c = ReportCache::default();
    assert!(c.get_fresh("k").is_none());
    c.put_fresh("k".into(), rep);
    c.age_fresh("k", Duration::from_secs(59));
    assert!(c.get_fresh("k").is_some(), "reused inside the window");
    c.age_fresh("k", Duration::from_secs(61));
    assert!(c.get_fresh("k").is_none(), "rebuilt after the window");
}

/// A report with two interfaces and two incidents that could not be attributed.
fn inconclusive_report() -> Report {
    let iface = |name: &str, role| crate::analyze::IfaceReport { iface: name.into(), role: Some(role), ..Default::default() };
    Report {
        ifaces: vec![iface("eth0", IfaceRole::Ethernet), iface("wlo1", IfaceRole::Wifi)],
        inconclusive_incidents: 2,
        ..Default::default()
    }
}

#[test]
fn a_cached_report_gets_the_headline_of_a_fresh_build_when_the_live_verdict_changes() {
    // Built while the monitor said Wi-Fi problem; now the paths are healthy again.
    let cached = build_report(inconclusive_report(), "s".into(), Some(Verdict::WifiProblem));
    assert_eq!(cached.response.inconclusive_incidents, 2);
    let fresh = build_report(inconclusive_report(), "s".into(), Some(Verdict::AllOk)).response;
    assert_eq!(fresh.verdict_code, "inconclusive", "the fresh build names the incidents it could not attribute");
    for live in [Some(Verdict::AllOk), Some(Verdict::Unknown), None] {
        let now = cached.with_live(live);
        let fresh = build_report(inconclusive_report(), "s".into(), live).response;
        assert_eq!(serde_json::to_value(&*now).unwrap(), serde_json::to_value(&fresh).unwrap(), "live {live:?}");
    }
    // The cached copy itself keeps the headline of its own build.
    assert_eq!(cached.response.verdict, Some(Verdict::WifiProblem));
}

// ---------- the running session is read incrementally ----------

fn base() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap()
}

fn sample(state: PathState) -> Record {
    let bad = state == PathState::LanDown;
    Record::Sample(Sample {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        link: LinkState::default(),
        gw: Some(if bad { ProbeResult::fail("timeout") } else { ProbeResult::ok(4.0) }),
        isp: None,
        net: MultiResult { ok: if bad { 0 } else { 3 }, of: 3, rtt_ms: Some(12.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: Some(5180),
        pkt_delta: None,
    })
}

/// Writes ticks `from..to` (one per second; seconds 100..110 of every 300 are an outage).
fn write(s: &mut SynthSession, from: i64, to: i64) {
    for i in from..to {
        let bad = (100..110).contains(&(i % 300));
        let mut recs = vec![sample(if bad { PathState::LanDown } else { PathState::Ok })];
        if i % 300 == 150 {
            recs.push(Record::Event(EventKind::HostAlert { alert: HostAlertKind::HighCpu, detail: "cpu".into(), iface: None }));
        }
        s.write(base() + TimeDelta::seconds(i), recs);
    }
}

fn as_json(r: &crate::analyze::Report) -> serde_json::Value {
    serde_json::to_value(r).unwrap()
}

#[test]
fn running_report_equals_a_full_read_after_every_refresh() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    let dir = s.dir().to_path_buf();
    let mut running = RunningSession::default();
    let mut next = 0;
    for end in [250, 280, 700, 1200] {
        write(&mut s, next, end);
        next = end;
        let live = running.report(&dir).unwrap();
        let full = analyze_session_raw(&dir).unwrap();
        assert_eq!(as_json(&live), as_json(&full), "after tick {end}");
    }
    assert!(!analyze_session_raw(&dir).unwrap().episodes.is_empty());
    s.finish().unwrap();
}

#[test]
fn running_session_is_forgotten_when_another_session_is_current() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth::meta("S", base()), base()).unwrap();
    write(&mut s, 0, 20);
    let dir = s.dir().to_path_buf();
    let mut running = RunningSession::default();
    running.report(&dir).unwrap();
    running.keep_only(Some(&dir));
    assert!(running.is_held(), "the running session stays");
    running.keep_only(Some(&d.path().join("other")));
    assert!(!running.is_held(), "a session that is not running is dropped");
    running.report(&dir).unwrap();
    running.keep_only(None);
    assert!(!running.is_held());
    assert!(running.report(&d.path().join("missing")).is_err());
    s.finish().unwrap();
}
