use super::*;
use crate::cli::test_log::Log;
use crate::cli::wire::{web_frontend_on, web_frontend_with};
use lw_check::readiness::ReadyItem;
use lw_config::IfaceConfig;
use lw_model::{EventKind, IfaceRole, Record};
use lw_run::{Frontend, RunOpts, StartFrontend};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{broadcast, oneshot};
use tracing::info;
use web::{CheckLevel, LineLevel, StartCheckPhase};

/// Longest wait for something that takes a few seconds at most.
const PATIENCE: Duration = Duration::from_secs(20);

fn line(level: Level, code: &'static str, name: &str, detail: &str, fix: Option<&str>) -> Item {
    Item { code, level, name: name.into(), detail: detail.into(), fix: fix.map(String::from) }
}

fn icmp_fail() -> Item {
    line(Level::Fail, "icmp_permission", "icmp permission", "gid 999", Some("set the ping_group_range sysctl"))
}

/// A check that gives `runs[n]` on its run `n` (the last one from then on).
fn fake(runs: Vec<fn() -> Vec<Item>>) -> (CheckFn, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let check: CheckFn = Arc::new(move || {
        let n = count.fetch_add(1, Ordering::SeqCst).min(runs.len() - 1);
        let items = runs[n]();
        Box::pin(async move { items })
    });
    (check, calls)
}

/// Waits until the newest run is in `phase`.
async fn wait_for(runner: &Runner, phase: StartCheckPhase) -> web::CheckRun {
    let mut state = runner.state.subscribe();
    let run = tokio::time::timeout(PATIENCE, state.wait_for(|r| r.phase == phase)).await;
    run.unwrap_or_else(|_| panic!("the check never became {phase:?}: {:?}", runner.state.borrow())).unwrap().clone()
}

/// Probes the loopback interface only, as the test of `cli/wire` does.
fn loopback_config(data_dir: &std::path::Path) -> Config {
    let mut cfg = Config {
        data_dir: data_dir.to_path_buf(),
        interfaces: vec![IfaceConfig { name: "lo".into(), role: Some(IfaceRole::Ethernet) }],
        ..Default::default()
    };
    cfg.targets.isp_hop_auto = false;
    cfg.targets.internet = vec![Ipv4Addr::LOCALHOST.into()];
    cfg.targets.tcp = Vec::new();
    cfg.targets.dns_servers = vec![Ipv4Addr::LOCALHOST.into()];
    cfg.speed.enabled = false;
    cfg.router.enabled = false;
    cfg.intervals.scan_s = 0;
    cfg.intervals.host_s = 0;
    cfg.intervals.lan_s = 0;
    cfg
}

async fn next_sample(feed: &mut broadcast::Receiver<Arc<lw_model::Envelope>>) {
    let sample = async {
        loop {
            match feed.recv().await {
                Ok(env) if matches!(env.rec, Record::Sample(_)) => return,
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("the monitor stopped"),
            }
        }
    };
    tokio::time::timeout(PATIENCE, sample).await.expect("the monitor records no sample");
}

async fn status(addr: SocketAddr) -> serde_json::Value {
    let mut s = tokio::net::TcpStream::connect(addr).await.expect("the web server listens");
    s.write_all(format!("GET /api/status HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
    let mut text = String::new();
    tokio::time::timeout(PATIENCE, s.read_to_string(&mut text)).await.unwrap().unwrap();
    let body = text.split_once("\r\n\r\n").unwrap().1;
    serde_json::from_str(body).unwrap_or_else(|e| panic!("{e}: {text}"))
}

/// Spec §6 row 1. One thread (the default of `tokio::test`): every task logs into the capture.
#[tokio::test]
async fn a_no_go_start_check_never_stops_the_run() {
    let log = Log::default();
    let _capture = log.capture();
    let data = tempfile::tempdir().unwrap();
    let mut cfg = loopback_config(data.path());
    let held = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let listen = held.local_addr().unwrap();
    cfg.web.listen = Some(listen);
    let (check, _) = fake(vec![|| vec![icmp_fail()]]);
    let runner = Runner::new(&cfg, check, PATIENCE);
    runner.start();

    let web = web_frontend_on(&cfg, Some(runner.feed()), held);
    let (feed_tx, feed_rx) = oneshot::channel();
    let frontend: StartFrontend = Box::new(move |f: Frontend| {
        let _ = feed_tx.send(f.live.feed.subscribe());
        web(f)
    });
    let monitor = tokio::spawn(lw_run::run(cfg.clone(), RunOpts::default(), Some(frontend)));
    let mut feed = feed_rx.await.unwrap();
    wait_for(&runner, StartCheckPhase::Done).await;
    next_sample(&mut feed).await;

    let card = status(listen).await["first_run"].clone();
    assert_eq!(card["phase"], "done", "{card}");
    assert_eq!(card["check"]["level"], "no_go");
    assert_eq!(card["check"]["items"][0]["fix"], "set the ping_group_range sysctl");
    let held = log.holds("start check: NO-GO; top action: set the ping_group_range sysctl", PATIENCE).await;
    assert!(held, "the log never got the line: {}", log.text());
    assert!(!monitor.is_finished(), "the monitor ended");
    monitor.abort();
}

/// Review 0846 r1 f3: the check at the start saw another program on the web port. The server gets the port
/// later, and a new check replaces the old line, so the card does not call the port of this UI busy.
#[tokio::test]
async fn a_late_start_of_the_ui_repeats_the_check_that_saw_the_port_busy() {
    let log = Log::default();
    let _capture = log.capture();
    let taken = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let listen = taken.local_addr().unwrap();
    let data = tempfile::tempdir().unwrap();
    let mut cfg = loopback_config(data.path());
    cfg.web.listen = Some(listen);
    let (check, calls) = fake(vec![|| vec![line(Level::Warn, "", "web port", "busy", Some("change [web] listen"))], Vec::new]);
    let runner = Runner::new(&cfg, check, PATIENCE);
    runner.start();
    let seen = wait_for(&runner, StartCheckPhase::Done).await;
    assert_eq!(seen.check.unwrap().lines.len(), 1);

    let web = web_frontend_with(&cfg, Some(runner.feed()), Some(runner.new_check()));
    let monitor = tokio::spawn(lw_run::run(cfg.clone(), RunOpts::default(), Some(web)));
    assert!(log.holds("web UI not available", PATIENCE).await, "the port was not busy: {}", log.text());
    assert_eq!(calls.load(Ordering::SeqCst), 1, "a new check while the port is busy");
    drop(taken);
    assert!(log.holds("web: UI on port ", PATIENCE).await, "no web server: {}", log.text());
    let mut state = runner.state.subscribe();
    let clean = state.wait_for(|r| r.phase == StartCheckPhase::Done && r.check.as_ref().is_some_and(|c| c.lines.is_empty()));
    tokio::time::timeout(PATIENCE, clean).await.expect("the old line stays").unwrap();
    let card = status(listen).await["first_run"].clone();
    assert_eq!(card["check"]["lines"].as_array().map(Vec::len), Some(0), "{card}");
    monitor.abort();
}

/// Task 0461: the level of the start check reaches the run (`RunOpts::readiness`, as `main.rs`
/// gives it): the run writes a `Readiness` event, and the live canary mark is "not healthy",
/// never "unknown".
#[tokio::test]
async fn a_no_go_start_check_is_recorded_by_the_run_and_marks_the_canary() {
    let data = tempfile::tempdir().unwrap();
    let cfg = loopback_config(data.path());
    let (check, _) = fake(vec![|| vec![icmp_fail()]]);
    let runner = Runner::new(&cfg, check, PATIENCE);
    let (live_tx, live_rx) = oneshot::channel();
    let frontend: StartFrontend = Box::new(move |f: Frontend| {
        let _ = live_tx.send(f.live.clone());
        let mut stop = f.stop;
        tokio::spawn(async move {
            let _ = stop.wait_for(|s| *s).await;
        })
    });
    let opts = RunOpts { readiness: Some(runner.readiness()), ..RunOpts::default() };
    let monitor = tokio::spawn(lw_run::run(cfg, opts, Some(frontend)));
    let live = live_rx.await.unwrap();
    let mut feed = live.feed.subscribe();
    runner.start();

    let event = async {
        loop {
            match feed.recv().await {
                Ok(env) if matches!(env.rec, Record::Event(EventKind::Readiness { .. })) => return env,
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("the monitor stopped"),
            }
        }
    };
    let env = tokio::time::timeout(PATIENCE, event).await.expect("the run writes no readiness event");
    assert!(matches!(env.rec, Record::Event(EventKind::Readiness { level: StartReadiness::NoGo })), "{:?}", env.rec);

    let want = Some((false, Some("readiness_no_go".to_string())));
    let marked = async {
        loop {
            next_sample(&mut feed).await;
            if live.read(|s| s.canary.clone()).map(|c| (c.healthy, c.reason)) == want {
                return;
            }
        }
    };
    let held = tokio::time::timeout(PATIENCE, marked).await;
    assert!(held.is_ok(), "the live mark stays {:?}", live.read(|s| s.canary.clone()));
    monitor.abort();
}

#[tokio::test]
async fn a_log_line_that_is_never_written_is_not_found() {
    assert!(!Log::default().holds("start check: NO-GO", Duration::from_millis(50)).await);
}

/// Task 0466: in the service, another test thread can call a log line first (as `journal` in a
/// test without a capture). The capture must still get that line when its own thread calls it.
/// Each line of the table is a new call site, so each one is a new first call.
#[test]
fn a_line_called_first_by_another_thread_is_captured() {
    macro_rules! lines { ($($n:literal)*) => { [$((|| info!("first called by another thread {}", $n)) as fn()),*] } }
    let lines = lines!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23);
    let log = Log::default();
    let _capture = log.capture();
    for (n, line) in lines.into_iter().enumerate() {
        std::thread::spawn(line).join().unwrap();
        line();
        let want = format!("first called by another thread {n}\n");
        assert!(log.text().contains(&want), "line {n} is missing: {}", log.text());
    }
}

/// Spec §6 row 2, the run itself: the new result replaces the old one.
#[tokio::test]
async fn a_new_run_replaces_the_result() {
    let (check, calls) = fake(vec![|| vec![icmp_fail()], Vec::new]);
    let runner = Runner::new(&Config::default(), check, PATIENCE);
    assert!(runner.start());
    let first = wait_for(&runner, StartCheckPhase::Done).await.check.unwrap();
    assert_eq!(first.level, CheckLevel::NoGo);

    assert!(runner.start());
    let running = runner.state.borrow().clone();
    assert_eq!((running.phase, running.check.as_ref()), (StartCheckPhase::Running, Some(&first)), "the old result stays");
    let second = wait_for(&runner, StartCheckPhase::Done).await.check.unwrap();
    assert_eq!((second.level, second.items.len(), second.lines.len()), (CheckLevel::Go, 0, 0));
    assert!(second.at > first.at);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

/// Spec §6 row 5, the journal: a host with a locked UI still has the record, without secrets.
#[tokio::test]
async fn the_journal_has_the_token_file_fix_and_no_secret() {
    let log = Log::default();
    let _capture = log.capture();
    let mut cfg = Config::default();
    cfg.web.token = Some("config-secret-0123456789".into());
    cfg.router.nvd_api_key = Some("nvd-secret-0123456789".into());
    let token_fail = || vec![line(Level::Fail, "", "web token", "the file is not valid", Some("sudo linkwatch web token --new"))];
    let (check, _) = fake(vec![token_fail]);
    let runner = Runner::new(&cfg, check, PATIENCE);
    runner.start();
    let result = wait_for(&runner, StartCheckPhase::Done).await;
    let text = log.text();
    assert!(text.contains("start check: GO\n"), "{text}");
    assert!(text.contains("start check: FAIL web token: the file is not valid; fix: sudo linkwatch web token --new"), "{text}");
    assert!(!format!("{text}{result:?}").contains("secret-0123"), "{text}");
}

/// Task 0556: the texts of the check name the data dir and the interface. The journal has neither the
/// path nor a MAC; the result for the web keeps the text.
#[tokio::test]
async fn the_journal_has_no_data_dir_and_no_mac_form_interface_name() {
    let log = Log::default();
    let _capture = log.capture();
    let cfg = Config { data_dir: "/srv/lw-anna/lw-data".into(), ..Default::default() };
    let fails = || {
        vec![
            line(Level::Fail, "data_dir", "data dir", "/srv/lw-anna/lw-data: Permission denied", Some("set data_dir")),
            line(Level::Fail, "", "interface wlx00005e005301", "enx00005e005302 and wlo1 have no link", None),
        ]
    };
    let runner = Runner::new(&cfg, fake(vec![fails]).0, PATIENCE);
    runner.start();
    let result = wait_for(&runner, StartCheckPhase::Done).await;
    let text = log.text();
    assert!(text.contains("start check: FAIL data dir: <dir>: Permission denied; fix: set data_dir"), "{text}");
    assert!(text.contains("start check: FAIL interface wifi-usb: eth-usb and wlo1 have no link"), "{text}");
    assert!(!text.contains("lw-anna") && !text.contains("5e0053"), "{text}");
    assert_eq!(result.check.unwrap().lines[0].detail, "/srv/lw-anna/lw-data: Permission denied");
}

/// Spec §6 row 9: a check that never ends, also one that blocks its thread.
#[tokio::test]
async fn a_check_that_never_ends_times_out() {
    let never: CheckFn = Arc::new(|| Box::pin(std::future::pending()));
    let (release, hold) = std::sync::mpsc::channel::<()>();
    let mut release = Some(release);
    let hold = Arc::new(Mutex::new(hold));
    let blocks: CheckFn = Arc::new(move || {
        let hold = hold.clone();
        Box::pin(async move {
            let _ = hold.lock().unwrap().recv();
            Vec::new()
        })
    });
    for (case, check) in [("never ready", never), ("blocks the thread", blocks)] {
        let runner = Runner::new(&Config::default(), check, Duration::from_millis(10));
        assert!(runner.start(), "{case}");
        let run = wait_for(&runner, StartCheckPhase::TimedOut).await;
        assert_eq!(run.check, None, "{case}");
        if case == "blocks the thread" {
            assert!(run.busy && !runner.start(), "{case}: the web layer must see the thread that hangs");
            drop(release.take());
        }
        let mut state = runner.state.subscribe();
        tokio::time::timeout(PATIENCE, state.wait_for(|r| !r.busy)).await.expect("the thread ends").unwrap();
    }
}

/// One run at a time: also a second start from the same process starts nothing.
#[tokio::test]
async fn a_run_that_goes_on_is_not_started_twice() {
    let (release, hold) = std::sync::mpsc::channel::<()>();
    let hold = Arc::new(Mutex::new(hold));
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let slow: CheckFn = Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
        let hold = hold.clone();
        Box::pin(async move {
            let _ = hold.lock().unwrap().recv();
            Vec::new()
        })
    });
    let runner = Runner::new(&Config::default(), slow, PATIENCE);
    assert!(runner.start());
    assert!(!runner.start());
    release.send(()).unwrap();
    wait_for(&runner, StartCheckPhase::Done).await;
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

/// Task 0481 f2: the new check of a session that a network change opened is a run of its own. A
/// run that goes on (it began on the network before) ends first, and its NO-GO is not the answer.
/// A run that does not end in time gives no level, not the GO of an earlier run.
#[tokio::test]
async fn a_new_check_is_a_run_of_its_own_after_the_run_that_goes_on() {
    let (release, hold) = std::sync::mpsc::channel::<()>();
    let hold = Arc::new(Mutex::new(hold));
    let (began, mut first_began) = tokio::sync::mpsc::unbounded_channel::<()>();
    let calls = Arc::new(AtomicUsize::new(0));
    // `early`: a later run began while the first one was still held.
    let (first_ended, early) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (count, ended, too_early) = (calls.clone(), first_ended.clone(), early.clone());
    let check: CheckFn = Arc::new(move || {
        let first = count.fetch_add(1, Ordering::SeqCst) == 0;
        if first {
            let _ = began.send(());
        } else if !ended.load(Ordering::SeqCst) {
            too_early.store(true, Ordering::SeqCst);
        }
        let (hold, ended) = (hold.clone(), ended.clone());
        Box::pin(async move {
            if first {
                let _ = hold.lock().unwrap().recv();
                ended.store(true, Ordering::SeqCst);
                return vec![icmp_fail()];
            }
            Vec::new()
        })
    });
    let runner = Runner::new(&Config::default(), check, PATIENCE);
    assert!(runner.start());
    tokio::time::timeout(PATIENCE, first_began.recv()).await.expect("the first run begins");
    let state = runner.state.subscribe();
    let mut own = runner.new_check().start();
    // One poll takes the own run to its wait for the run that goes on: it claims no run (the
    // state that the web reads stays) and calls no check.
    let first = std::future::poll_fn(|cx| std::task::Poll::Ready(own.as_mut().poll(cx))).await;
    assert!(first.is_pending(), "the own run ended before the run that goes on");
    assert!(!state.has_changed().unwrap(), "the own run claimed a run while the run before went on");
    assert_eq!(calls.load(Ordering::SeqCst), 1, "the own run waits for the run that goes on");
    release.send(()).unwrap();
    let got = tokio::time::timeout(PATIENCE, own).await.expect("the own run ends");
    assert_eq!((got, calls.load(Ordering::SeqCst)), (Some(StartReadiness::Go), 2));
    assert!(!early.load(Ordering::SeqCst), "the own run began while the run before went on");

    let (check, _) = fake(vec![Vec::new, || vec![icmp_fail()]]);
    let never: CheckFn = Arc::new(move || {
        let items = check();
        Box::pin(async move {
            let items = items.await;
            if items.is_empty() { items } else { std::future::pending().await }
        })
    });
    let runner = Runner::new(&Config::default(), never, Duration::from_millis(500));
    assert!(runner.start());
    assert_eq!(wait_for(&runner, StartCheckPhase::Done).await.check.map(|c| c.level), Some(CheckLevel::Go));
    let got = tokio::time::timeout(PATIENCE, runner.new_check().start()).await.expect("the limit ends the run");
    assert_eq!(got, None, "a run that timed out gives no level");

    // r1 f3: a run before writes its level late (its `publish` comes after it freed `busy`), while
    // the own run goes on; then the own run times out. It gives no level, not that late one.
    let hangs: CheckFn = Arc::new(|| Box::pin(std::future::pending()));
    let runner = Runner::new(&Config::default(), hangs, Duration::from_millis(500));
    let own = tokio::spawn(runner.new_check().start());
    let mut state = runner.state.subscribe();
    tokio::time::timeout(PATIENCE, state.wait_for(|r| r.busy)).await.expect("the own run starts").unwrap();
    runner.level.send_replace(Some(StartReadiness::Go));
    let got = tokio::time::timeout(PATIENCE, own).await.expect("the limit ends the run").unwrap();
    assert_eq!(got, None, "a late level of a run before is not the answer");
}

/// Spec §6 row 11: a FAIL line without a readiness code stays listed; the level stays GO.
#[test]
fn a_fail_line_without_a_code_is_listed_and_the_level_stays_go() {
    let items = vec![
        line(Level::Ok, "", "clock", "NTP synchronized", None),
        line(Level::Info, "", "target network", "path down", Some("nothing to do")),
        line(Level::Fail, "", "web token", "the file is not valid", Some("sudo linkwatch web token --new")),
        line(Level::Warn, "", "other", "something", None),
    ];
    let got = web_check(&items, &lw_check::readiness::assess(&items, &Config::default()));
    assert_eq!((got.level, got.items.len()), (CheckLevel::Go, 0));
    let lines: Vec<_> = got.lines.iter().map(|l| (l.level, l.name.as_str(), l.fix.as_deref())).collect();
    let want = [(LineLevel::Fail, "web token", Some("sudo linkwatch web token --new")), (LineLevel::Warn, "other", None)];
    assert_eq!(lines, want);
}

/// Task 0447: a dead path changes the level of the start check.
#[test]
fn a_coded_dead_path_line_changes_the_level() {
    for code in ["iface_missing", "iface_no_ipv4", "no_default_route", "gateway_silent"] {
        let items = [line(Level::Fail, code, "iface wlan0 (Wifi)", "dead", Some("repair it"))];
        let got = web_check(&items, &readiness::assess(&items, &Config::default()));
        assert_eq!((got.level, got.items.len(), got.lines.len()), (CheckLevel::GoWithCaveats, 1, 1), "{code}");
    }
}

/// Task 0458: a Wi-Fi path that the OS has not joined is the top action of the card when it is the only problem.
#[test]
fn a_wifi_path_that_is_not_joined_is_the_top_action_of_the_card() {
    let fix = r#"sudo nmcli device wifi connect "<network>" --ask"#;
    let items = [line(Level::Warn, "wifi_not_connected", "wifi wlan9", "path not connected", Some(fix))];
    let got = web_check(&items, &readiness::assess(&items, &Config::default()));
    let top = got.items.first().map(|i| (i.code.as_str(), i.fix.as_str(), i.blocking));
    assert_eq!((got.level, top), (CheckLevel::GoWithCaveats, Some(("wifi_not_connected", fix, false))));
}

/// Tasks 0447 and 0449, with the real checks: the only path is missing.
#[tokio::test]
async fn a_missing_interface_has_the_same_level_in_check_and_at_start() {
    let data = tempfile::tempdir().unwrap();
    let mut cfg = loopback_config(data.path());
    cfg.interfaces = vec![IfaceConfig { name: "lwabsent0".into(), role: Some(IfaceRole::Wifi) }];
    cfg.web.enabled = false;
    let at = |items: Vec<Item>| {
        let got = web_check(&items, &readiness::assess(&items, &cfg));
        let named = got.items.iter().any(|i| i.code == "iface_missing" && i.fix.contains("lwabsent0"));
        // One blocker: a host without the ICMP permission gets that one alone.
        let blocks = |code| got.items.iter().any(|i| i.code == code && i.blocking);
        assert!(named && blocks("icmp_permission") != blocks("no_live_path"), "{:?}", got.items);
        got.level
    };
    assert_eq!(at(check::check(&cfg, web::owner_fingerprint).await), CheckLevel::NoGo);
    assert_eq!(at(check::check_at_start(&cfg).await), CheckLevel::NoGo);
}

/// Spec §6 row 14: the journal line of a host without the web UI. The top item comes first.
#[test]
fn the_summary_line_names_the_level_and_the_top_action() {
    let blocker = ReadyItem {
        code: "icmp_permission",
        spoils: "every answer",
        evidence: "gid 999".into(),
        fix: "set the sysctl".into(),
        blocking: true,
    };
    let caveat = ReadyItem { code: "no_wired_path", fix: "plug a cable".into(), blocking: false, ..blocker.clone() };
    let ready = |level, top, items| Readiness { level, top, items };
    // (readiness, journal line, codes of the web items in order)
    let rows = [
        (ready(ReadyLevel::NoGo, Some(blocker.clone()), vec![]), "start check: NO-GO; top action: set the sysctl", 1),
        (ready(ReadyLevel::GoWithCaveats, Some(caveat), vec![blocker]), "start check: GO WITH CAVEATS; top action: plug a cable", 2),
        (ready(ReadyLevel::Go, None, vec![]), "start check: GO", 0),
    ];
    for (r, want, count) in rows {
        assert_eq!(summary_line(&r), want);
        let items = web_check(&[], &r).items;
        assert_eq!(items.len(), count);
        assert_eq!(items.first().map(|i| &i.fix), r.top.as_ref().map(|i| &i.fix));
    }
}
