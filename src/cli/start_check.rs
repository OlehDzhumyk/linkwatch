//! The start check of the running service (task 0419, docs/design/first-run.md §2): it runs
//! `check_at_start` beside the measurement, writes the result to the journal and publishes it for
//! the web UI. The measurement never waits for it and never stops for it. The rules are those of
//! `check` and its readiness advisor; this file holds none.

mod recheck;

use lw_check::readiness::{self, Readiness, ReadyLevel};
use lw_check::{self as check, Item, Level};
use lw_config::Config;
use lw_web as web;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tracing::{info, warn};

/// One run of the check. The service gives `check_at_start`; tests give a fake. The future runs on
/// the thread that makes it.
pub(crate) type CheckFn = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Vec<Item>>>> + Send + Sync>;

/// The start check of one process: one run at a time.
#[derive(Clone)]
pub(crate) struct Runner {
    cfg: Arc<Config>,
    check: CheckFn,
    limit: Duration,
    state: Arc<watch::Sender<web::CheckRun>>,
}

impl Runner {
    pub(crate) fn new(cfg: &Config, check: CheckFn, limit: Duration) -> Self {
        let state = watch::Sender::new(web::CheckRun { phase: web::StartCheckPhase::Running, check: None, busy: false });
        Self { cfg: Arc::new(cfg.clone()), check, limit, state: Arc::new(state) }
    }

    /// Starts one run in the background. False while a run goes on.
    pub(crate) fn start(&self) -> bool {
        self.launch().is_some()
    }

    /// The task of a new run says whether a path failed. None while a run goes on.
    fn launch(&self) -> Option<JoinHandle<bool>> {
        let claimed = self.state.send_if_modified(|r| {
            let free = !r.busy;
            if free {
                (r.phase, r.busy) = (web::StartCheckPhase::Running, true);
            }
            free
        });
        if !claimed {
            return None;
        }
        let (tx, rx) = oneshot::channel();
        let (check, limit, free) = (self.check.clone(), self.limit, Free(self.state.clone()));
        // A thread with its own runtime: `check` reads files and asks sockets in blocking calls,
        // which must not hold a worker of the monitor. A check that hangs stays on this thread.
        let thread = std::thread::Builder::new().name("start-check".into()).spawn(move || {
            let items = run_here(&check, limit);
            drop(free);
            let _ = tx.send(items);
        });
        if let Err(e) = thread {
            warn!("start check: cannot start a thread: {e}");
        }
        Some(tokio::spawn(self.clone().publish(rx)))
    }

    /// Waits for the thread, at most the time limit, then logs and publishes what it found. True
    /// when a path failed that can still come up.
    async fn publish(self, found: oneshot::Receiver<Option<Vec<Item>>>) -> bool {
        let items = tokio::time::timeout(self.limit, found).await.ok().and_then(Result::ok).flatten();
        let Some(items) = items else {
            warn!("start check: did not finish in {} s; run `linkwatch check` on the device", self.limit.as_secs());
            self.state.send_modify(|r| r.phase = web::StartCheckPhase::TimedOut);
            return false;
        };
        let ready = readiness::assess(&items, &self.cfg);
        journal(&items, &ready);
        let check = Some(web_check(&items, &ready));
        self.state.send_modify(|r| (r.phase, r.check) = (web::StartCheckPhase::Done, check));
        check::path_may_come_up(&items)
    }

    /// What the web server gets: the results, and the way to start a new run.
    pub(crate) fn feed(&self) -> web::StartCheckFeed {
        let runner = self.clone();
        web::StartCheckFeed::new(self.state.subscribe(), Arc::new(move || runner.start()))
    }
}

/// Marks the thread of a run as ended, also when the check panics.
struct Free(Arc<watch::Sender<web::CheckRun>>);

impl Drop for Free {
    fn drop(&mut self) {
        self.0.send_modify(|r| r.busy = false);
    }
}

/// Runs the check on this thread. None: no runtime, or the check did not end within `limit`.
fn run_here(check: &CheckFn, limit: Duration) -> Option<Vec<Item>> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    runtime.block_on(async { tokio::time::timeout(limit, check()).await.ok() })
}

/// Starts the check of the service. `linkwatch run` calls it before the monitor.
pub(crate) fn spawn(cfg: &Config) -> web::StartCheckFeed {
    let own = Arc::new(cfg.clone());
    let check: CheckFn = Arc::new(move || {
        let cfg = own.clone();
        Box::pin(async move { check::check_at_start(&cfg).await })
    });
    let runner = Runner::new(cfg, check, Duration::from_secs(web::limits::START_CHECK_TIMEOUT_S));
    runner.start_first(tokio::time::sleep);
    runner.feed()
}

/// The record of a result, also for a host without the web UI: the summary line, then every `FAIL`
/// line of the check. Those hold every blocking item and the lines without a readiness code, such
/// as a bad token file.
fn journal(items: &[Item], ready: &Readiness) {
    info!("{}", summary_line(ready));
    for i in items.iter().filter(|i| i.level == Level::Fail) {
        let fix = i.fix.as_ref().map(|f| format!("; fix: {f}")).unwrap_or_default();
        warn!("start check: FAIL {}: {}{fix}", i.name, i.detail);
    }
}

/// The first journal line of a result.
fn summary_line(ready: &Readiness) -> String {
    let word = match ready.level {
        ReadyLevel::Go => "GO",
        ReadyLevel::GoWithCaveats => "GO WITH CAVEATS",
        ReadyLevel::NoGo => "NO-GO",
    };
    let top = ready.top.as_ref().map(|t| format!("; top action: {}", t.fix)).unwrap_or_default();
    format!("start check: {word}{top}")
}

/// The result of `check` and the advisor in the types of the web API.
fn web_check(items: &[Item], ready: &Readiness) -> web::StartCheck {
    let level = match ready.level {
        ReadyLevel::Go => web::CheckLevel::Go,
        ReadyLevel::GoWithCaveats => web::CheckLevel::GoWithCaveats,
        ReadyLevel::NoGo => web::CheckLevel::NoGo,
    };
    let advice = ready.top.iter().chain(&ready.items).map(|i| web::StartCheckItem {
        code: i.code.into(),
        spoils: i.spoils.into(),
        evidence: i.evidence.clone(),
        fix: i.fix.clone(),
        blocking: i.blocking,
    });
    web::StartCheck { level, at: chrono::Utc::now(), items: advice.collect(), lines: items.iter().filter_map(web_line).collect() }
}

/// A check line with something to repair; None for `ok` and `info`.
fn web_line(i: &Item) -> Option<web::StartCheckLine> {
    let level = match i.level {
        Level::Warn => web::LineLevel::Warn,
        Level::Fail => web::LineLevel::Fail,
        Level::Ok | Level::Info => return None,
    };
    Some(web::StartCheckLine { level, name: i.name.clone(), detail: i.detail.clone(), fix: i.fix.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::wire::web_frontend_with;
    use lw_check::readiness::ReadyItem;
    use lw_config::IfaceConfig;
    use lw_model::{IfaceRole, Record};
    use lw_run::{Frontend, RunOpts, StartFrontend};
    use std::net::{Ipv4Addr, SocketAddr};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::{Notify, broadcast, oneshot};
    use web::{CheckLevel, LineLevel, StartCheckPhase};

    /// Longest wait for something that takes a few seconds at most.
    const PATIENCE: Duration = Duration::from_secs(20);

    /// The log lines of this thread. Each write wakes `holds`.
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>, Arc<Notify>);

    impl std::io::Write for Log {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            self.1.notify_one();
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Log {
        /// Captures what the current thread logs while the guard lives.
        fn capture(&self) -> tracing::subscriber::DefaultGuard {
            let log = self.clone();
            tracing::subscriber::set_default(tracing_subscriber::fmt().with_ansi(false).with_writer(move || log.clone()).finish())
        }

        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
        }

        /// Waits until the log holds `want`, woken by each write (no sleep, no sample count). False after `limit`.
        async fn holds(&self, want: &str, limit: Duration) -> bool {
            let found = async {
                while !self.text().contains(want) {
                    self.1.notified().await;
                }
            };
            tokio::time::timeout(limit, found).await.is_ok()
        }
    }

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
        no_go_body().await
    }

    // TEMP stress (0460): 20 copies of the test, to run beside the other tests of the binary.
    macro_rules! stress {
        ($($n:ident)*) => { $( #[tokio::test] async fn $n() { no_go_body().await } )* };
    }
    stress!(s01 s02 s03 s04 s05 s06 s07 s08 s09 s10 s11 s12 s13 s14 s15 s16 s17 s18 s19 s20);

    async fn no_go_body() {
        let log = Log::default();
        let _capture = log.capture();
        let data = tempfile::tempdir().unwrap();
        let mut cfg = loopback_config(data.path());
        let listen = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        cfg.web.listen = Some(listen);
        let (check, _) = fake(vec![|| vec![icmp_fail()]]);
        let runner = Runner::new(&cfg, check, PATIENCE);
        runner.start();

        let web = web_frontend_with(&cfg, Some(runner.feed()));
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
        let line = "start check: NO-GO; top action: set the ping_group_range sysctl";
        assert!(log.holds(line, PATIENCE).await, "the log never got the line: {}", log.text());
        assert!(!monitor.is_finished(), "the monitor ended");
        monitor.abort();
    }

    /// The wait for a log line fails when the line is never written.
    #[tokio::test]
    async fn a_log_line_that_is_never_written_is_not_found() {
        assert!(!Log::default().holds("start check: NO-GO", Duration::from_millis(50)).await);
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
        assert_eq!(at(check::check(&cfg).await), CheckLevel::NoGo);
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
}
