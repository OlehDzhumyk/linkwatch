//! The start check in the web layer (task 0419, docs/design/first-run.md §6): the status field,
//! the card window and who may start a new run. The check function is a fake.

use super::start_check::{CheckLevel, CheckRun, StartCheck, StartCheckFeed, StartCheckItem, StartCheckPhase, first_run};
use super::test_util::{JSON, TOK, json, raw, status_and_body, switches};
use super::*;
use chrono::{TimeDelta, Utc};
use std::sync::atomic::{AtomicUsize, Ordering};

fn result(level: CheckLevel) -> StartCheck {
    let items = match level {
        CheckLevel::Go => Vec::new(),
        _ => vec![StartCheckItem {
            code: "icmp_permission".into(),
            spoils: "every answer".into(),
            evidence: "gid 999".into(),
            fix: "set the sysctl".into(),
            blocking: true,
        }],
    };
    StartCheck { level, at: Utc::now(), items, lines: Vec::new() }
}

fn done(level: CheckLevel) -> CheckRun {
    CheckRun { phase: StartCheckPhase::Done, check: Some(result(level)), busy: false }
}

/// A server with a fake start check. `state` is what the binary would publish.
struct Server {
    addr: SocketAddr,
    state: Arc<watch::Sender<CheckRun>>,
    calls: Arc<AtomicUsize>,
}

async fn serve_check(token: Option<&str>, open_view: bool, file: Option<TokenFile>) -> Server {
    let state = Arc::new(watch::Sender::new(done(CheckLevel::NoGo)));
    let calls = Arc::new(AtomicUsize::new(0));
    let (s2, c2) = (state.clone(), calls.clone());
    let recheck = Arc::new(move || {
        c2.fetch_add(1, Ordering::SeqCst);
        s2.send_modify(|r| r.phase = StartCheckPhase::Running);
        true
    });
    let opts = WebRouterOpts {
        start_check: Some(StartCheckFeed::new(state.subscribe(), recheck)),
        open_view,
        token_file: file,
        ..Default::default()
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (dir, token) = (PathBuf::from("/nonexistent"), token.map(str::to_string));
    tokio::spawn(serve_on_with_opts(listener, Live::new(), dir, None, token, None, opts, std::future::pending()));
    Server { addr, state, calls }
}

fn cookie() -> String {
    format!("Cookie: linkwatch_token={TOK}")
}

async fn send(addr: SocketAddr, method: &str, path: &str, headers: &[&str]) -> String {
    let body = if method == "POST" { "{}" } else { "" };
    let mut extra: String = headers.iter().map(|h| format!("{h}\r\n")).collect();
    // As a browser does: the guard refuses a POST with a cookie and without an `Origin` (task 0567).
    if method == "POST" && !headers.iter().any(|h| h.starts_with("Origin:")) {
        extra.push_str(&format!("Origin: http://{addr}\r\n"));
    }
    let req =
        format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    raw(addr, &req).await
}

/// `first_run` of the status that a request with `headers` gets.
async fn card(addr: SocketAddr, headers: &[&str]) -> serde_json::Value {
    let (code, body) = status_and_body(&send(addr, "GET", "/api/status", headers).await);
    assert_eq!(code, 200, "{body}");
    json(&body)["first_run"].clone()
}

async fn recheck(addr: SocketAddr, headers: &[&str]) -> (u16, String) {
    status_and_body(&send(addr, "POST", "/api/start-check", headers).await)
}

/// Spec §6 row 2: the owner starts a new run and its result replaces the old one.
#[tokio::test]
async fn the_owner_checks_again_and_the_card_shows_the_new_result() {
    let s = serve_check(Some(TOK), false, None).await;
    let owner = cookie();
    let before = card(s.addr, &[&owner]).await;
    assert_eq!(before["phase"], "done", "{before}");
    assert_eq!(before["check"]["level"], "no_go");
    assert_eq!(before["check"]["items"][0]["fix"], "set the sysctl");
    assert_eq!(before["can_recheck"], true);

    let (code, body) = recheck(s.addr, &[&owner, JSON]).await;
    assert_eq!(code, 202, "{body}");
    assert_eq!(json(&body)["phase"], "running");
    assert_eq!(switches(&s.calls), 1);
    let while_running = card(s.addr, &[&owner]).await;
    assert_eq!(while_running["phase"], "running");
    assert_eq!(while_running["check"], before["check"], "the old result stays while a run goes on");
    assert_eq!(while_running["baseline_at"], before["baseline_at"], "one start, one summary time");

    s.state.send_replace(done(CheckLevel::Go));
    let after = card(s.addr, &[&owner]).await;
    assert_eq!(after["check"]["level"], "go", "{after}");
    assert_eq!(after["check"]["items"], serde_json::json!([]));
}

/// Spec §6 row 3: one run at a time, then at most one start per 30 s.
#[tokio::test]
async fn a_second_run_waits_for_the_first_and_for_the_gap() {
    let s = serve_check(Some(TOK), false, None).await;
    let owner = cookie();
    assert_eq!(recheck(s.addr, &[&owner, JSON]).await.0, 202);
    let (code, body) = recheck(s.addr, &[&owner, JSON]).await;
    assert_eq!(code, 409, "{body}");

    s.state.send_replace(done(CheckLevel::Go));
    let text = send(s.addr, "POST", "/api/start-check", &[&owner, JSON]).await;
    assert_eq!(status_and_body(&text).0, 429, "{text}");
    let wait: u64 = text.to_ascii_lowercase().split("retry-after: ").nth(1).unwrap().split("\r\n").next().unwrap().parse().unwrap();
    assert!((1..=30).contains(&wait), "{wait}");
    assert_eq!(switches(&s.calls), 1, "a refused request starts nothing");
}

/// A check that hangs keeps the one run: the card offers no button, a request says why, and
/// it takes no rate slot, because it starts nothing.
#[tokio::test]
async fn a_hung_run_offers_no_button_and_takes_no_rate_slot() {
    let s = serve_check(Some(TOK), false, None).await;
    let owner = cookie();
    s.state.send_modify(|r| (r.phase, r.busy) = (StartCheckPhase::TimedOut, true));
    assert_eq!(card(s.addr, &[&owner]).await["can_recheck"], false);
    let (code, body) = recheck(s.addr, &[&owner, JSON]).await;
    assert_eq!(code, 409, "{body}");
    let command = "sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check";
    assert!(body.contains("did not end") && body.contains(command), "{body}");
    assert_eq!(switches(&s.calls), 0);

    // The thread ends at last: the next request starts a run at once.
    s.state.send_modify(|r| r.busy = false);
    assert_eq!(card(s.addr, &[&owner]).await["can_recheck"], true);
    assert_eq!(recheck(s.addr, &[&owner, JSON]).await.0, 202);
}

/// Spec §6 row 4: nobody but the owner starts a run.
#[tokio::test]
async fn only_the_owner_starts_a_run() {
    let owner = cookie();
    let signed = serve_check(Some(TOK), false, None).await;
    assert_eq!(recheck(signed.addr, &[JSON]).await.0, 401, "no cookie");
    let origin = "Origin: http://evil.example";
    assert_eq!(recheck(signed.addr, &[&owner, JSON, origin]).await.0, 403, "cross-origin");
    assert_eq!(recheck(signed.addr, &[&owner, JSON, "Sec-Fetch-Site: cross-site"]).await.0, 403, "cross-site");
    assert_eq!(recheck(signed.addr, &[&owner]).await.0, 415, "not JSON");
    assert_eq!(switches(&signed.calls), 0);

    let open = serve_check(None, false, None).await;
    assert_eq!(recheck(open.addr, &[JSON]).await.0, 403, "a UI without a token");
    assert_eq!(card(open.addr, &[]).await["can_recheck"], false);
    assert_eq!(switches(&open.calls), 0);

    let guest = serve_check(Some(TOK), true, None).await;
    assert_eq!(card(guest.addr, &[]).await["can_recheck"], false, "a reader of the open view");
    assert_eq!(card(guest.addr, &[&owner]).await["can_recheck"], true);
    assert_eq!(recheck(guest.addr, &[JSON]).await.0, 401);
    assert_eq!(switches(&guest.calls), 0);
}

/// Spec §6 row 5: a locked server (bad token file at start) shows nothing and starts nothing.
#[tokio::test]
async fn a_locked_server_shows_no_card_and_starts_no_run() {
    let bad = TokenFile {
        path: PathBuf::from("/nonexistent/web-credentials.toml"),
        recheck: Duration::ZERO,
        read: |_| TokenRead::Bad("not valid".into()),
        open_if_missing: false,
    };
    let s = serve_check(None, false, Some(bad)).await;
    let (code, body) = status_and_body(&send(s.addr, "GET", "/api/status", &[]).await);
    assert_eq!(code, 401, "{body}");
    assert!(!body.contains("icmp_permission"), "{body}");
    assert_eq!(recheck(s.addr, &[&cookie(), JSON]).await.0, 401);
    assert_eq!(switches(&s.calls), 0);
}

/// Spec §6 rows 7 and 8: the server decides when the summary is due and when the card is over.
#[test]
fn the_card_window_and_the_summary_time_follow_the_service_start() {
    let started = Utc::now();
    // (seconds after the start, level) -> None: no card; Some(summary due)
    let rows = [
        (0, Some(CheckLevel::Go), Some(false)),
        (899, Some(CheckLevel::Go), Some(false)),
        (900, Some(CheckLevel::Go), Some(true)),
        (3599, Some(CheckLevel::GoWithCaveats), Some(true)),
        (3601, Some(CheckLevel::Go), None),
        (3601, Some(CheckLevel::GoWithCaveats), None),
        (3601, Some(CheckLevel::NoGo), Some(true)),
        (86_400, Some(CheckLevel::NoGo), Some(true)),
        // No result yet (the first run goes on or timed out): the window alone decides.
        (10, None, Some(false)),
        (3601, None, None),
    ];
    for (up, level, want) in rows {
        let run = CheckRun { phase: StartCheckPhase::Done, check: level.map(result), busy: false };
        let got = first_run(&run, Duration::from_secs(up), started, false);
        assert_eq!(got.as_ref().map(|c| c.baseline_ready), want, "{up} s, {level:?}");
        if let Some(c) = got {
            assert_eq!(c.baseline_at, started + TimeDelta::seconds(900), "{up} s");
        }
    }
}

/// The UI keys "Hide" by `baseline_at`: the drift of the wall clock must not move the service
/// start, and a clock that was set (NTP after a boot) must.
#[test]
fn only_a_set_clock_moves_the_service_start() {
    let state = watch::Sender::new(done(CheckLevel::Go));
    let feed = StartCheckFeed::new(state.subscribe(), Arc::new(|| true));
    let first = feed.started(Utc::now(), Duration::ZERO);
    // (seconds up, seconds that the wall clock is off) -> seconds that the start moved since `first`
    let rows = [(100, 4, 0), (200, -4, 0), (300, 3600, 3600), (400, 3603, 3600), (500, -60, -60)];
    for (up, off, moved) in rows {
        let now = first + TimeDelta::seconds(up + off);
        let got = feed.started(now, Duration::from_secs(up.unsigned_abs()));
        assert_eq!(got, first + TimeDelta::seconds(moved), "{up} s up, clock off by {off} s");
    }
}
