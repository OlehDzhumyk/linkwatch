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

/// The fixture of task 0432 (lw-run `escalate_input::FIXTURE`), moved to yesterday: the web reads
/// the clock of now. Gives the data dir and the 3 incident starts, oldest first.
fn escalate_fixture() -> (tempfile::TempDir, Vec<chrono::DateTime<chrono::Utc>>) {
    use crate::model::daily_summary::daily_file;
    use crate::model::{DailyRead, DailySummary};
    const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/compat/escalate/20260301-120000");
    let d = tempfile::tempdir().unwrap();
    let session = d.path().join("20260301-120000");
    std::fs::create_dir_all(session.join("daily")).unwrap();
    std::fs::copy(format!("{FIXTURE}/meta.json"), session.join("meta.json")).unwrap();
    let text = std::fs::read_to_string(format!("{FIXTURE}/daily/20260302.json")).unwrap();
    let DailyRead::Read(mut s) = DailySummary::from_json(text.as_bytes()) else { panic!("the fixture loads") };
    let yesterday = chrono::Utc::now().date_naive().pred_opt().unwrap();
    let shift = yesterday - s.day;
    s.day = yesterday;
    for o in &mut s.outages {
        (o.start, o.end) = (o.start + shift, o.end + shift);
    }
    std::fs::write(daily_file(&session, yesterday), serde_json::to_vec(&*s).unwrap()).unwrap();
    (d, s.outages.iter().map(|o| o.start).collect())
}

/// A running session whose config (as `meta.json` stores it) has a Wi-Fi and a cable path and `accept`.
fn session_with(accept: &str) -> crate::model::SessionMeta {
    let text = format!(
        "[advisor]\naccept = [{accept}]\n[[interfaces]]\nname = \"wlo1\"\nrole = \"wifi\"\n[[interfaces]]\nname = \"eth0\"\nrole = \"ethernet\"\n"
    );
    let mut meta = meta_at("20260301-120000", None, chrono::Utc::now());
    meta.config = lw_run::config_json(&lw_config::Config::from_toml(&text).unwrap());
    meta
}

/// Task 0432, Reject 1 (web): `GET /api/level` gives the item of `check` and the run for the
/// fixture (code, step, blind, the 3 starts); an accepted code gives none; 2 incidents give none
/// after the run writes the summary again.
#[tokio::test]
async fn the_level_answer_has_the_escalation_item_of_the_fixture() {
    let (d, starts) = escalate_fixture();
    let live = crate::live::Live::new();
    live.update(|s| s.session = Some(session_with("")));
    let (addr, _stop) = start(live.clone(), d.path().to_path_buf(), None).await;
    let v = json(&get(addr, "/api/level").await.1);
    let e = &v["escalation"];
    let item = (e["code"].clone(), e["step"].clone(), e["blind"].clone(), e["days"].clone());
    assert_eq!(item, ("escalate_diagnose".into(), "diagnose".into(), "busy_channel".into(), 7.into()), "{v}");
    let got: Vec<chrono::DateTime<chrono::Utc>> = serde_json::from_value(e["incidents"].clone()).unwrap();
    assert_eq!(got, starts);

    live.update(|s| s.session = Some(session_with(r#""escalate_diagnose", "escalate_deep""#)));
    assert_eq!(json(&get(addr, "/api/level").await.1)["escalation"], serde_json::Value::Null, "accepted codes give none");

    live.update(|s| s.session = Some(session_with("")));
    let file = crate::model::daily_summary::daily_file(&d.path().join("20260301-120000"), starts[0].date_naive());
    let text = std::fs::read_to_string(&file).unwrap();
    let mut s: serde_json::Value = serde_json::from_str(&text).unwrap();
    s["outages"].as_array_mut().unwrap().pop();
    std::fs::write(&file, s.to_string()).unwrap();
    // Review 0432 r1 f2: the same day reads no daily file again; the run says when it wrote one.
    assert_eq!(json(&get(addr, "/api/level").await.1)["escalation"]["code"], "escalate_diagnose", "kept for the day");
    lw_run::escalate_input::summary_written();
    assert_eq!(json(&get(addr, "/api/level").await.1)["escalation"], serde_json::Value::Null, "2 incidents give none");
}

/// Task 0487 (quality review should 3): two `GET /api/level` read the events stream of the running
/// session once; a new level event shows at the next request.
#[tokio::test]
async fn two_level_requests_read_the_events_stream_once() {
    use crate::model::{Envelope, EventKind, EvidenceLevel, EvidenceLevelEvent, LevelWhy, Record};
    let d = tempfile::tempdir().unwrap();
    let session = d.path().join("20260301-120000");
    std::fs::create_dir_all(&session).unwrap();
    let events = session.join("events-20260301.jsonl");
    let line = |seq: u64, ev: EventKind| {
        let env = Envelope { v: 1, run: "r".into(), seq, ts: chrono::Utc::now(), mono_ns: 0, rec: Record::Event(ev) };
        serde_json::to_string(&env).unwrap() + "\n"
    };
    let level = |level, why| {
        EventKind::EvidenceLevel(EvidenceLevelEvent { level, configured: EvidenceLevel::Basic, until: None, why, not_met: vec![] })
    };
    let mut text: String = (1..=20).map(|s| line(s, EventKind::Note { text: "x".into() })).collect();
    text += &line(21, level(EvidenceLevel::Basic, LevelWhy::Start));
    std::fs::write(&events, &text).unwrap();
    let live = crate::live::Live::new();
    live.update(|s| s.session = Some(session_with("")));
    let (addr, _stop) = start(live, d.path().to_path_buf(), None).await;

    assert_eq!(json(&get(addr, "/api/level").await.1)["level"], "basic");
    assert_eq!(json(&get(addr, "/api/level").await.1)["level"], "basic");
    assert_eq!(lw_run::level_task::level_lines_read(&session), 21, "the second request reads no line");

    text += &line(22, level(EvidenceLevel::Diagnose, LevelWhy::Config));
    std::fs::write(&events, &text).unwrap();
    assert_eq!(json(&get(addr, "/api/level").await.1)["level"], "diagnose", "a new level event shows at the next request");
}
