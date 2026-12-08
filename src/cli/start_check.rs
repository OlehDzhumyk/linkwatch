//! The start check of the running service (task 0419, docs/design/first-run.md §2): it runs
//! `check_at_start` beside the measurement, writes the result to the journal and publishes it for
//! the web UI. The measurement never waits for it and never stops for it. The rules are those of
//! `check` and its readiness advisor; this file holds none.

use lw_check::readiness::Readiness;
use lw_check::{self as check, Item};
use lw_config::Config;
use lw_web as web;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use tokio::sync::watch;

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
    /// A thread still runs the check (also after the time limit, when it hangs).
    busy: Arc<AtomicBool>,
}

impl Runner {
    pub(crate) fn new(cfg: &Config, check: CheckFn, limit: Duration) -> Self {
        let state = watch::Sender::new(web::CheckRun { phase: web::StartCheckPhase::Running, check: None });
        Self { cfg: Arc::new(cfg.clone()), check, limit, state: Arc::new(state), busy: Arc::default() }
    }

    /// Starts one run in the background. False while a run goes on.
    pub(crate) fn start(&self) -> bool {
        false
    }

    /// What the web server gets: the results, and the way to start a new run.
    pub(crate) fn feed(&self) -> web::StartCheckFeed {
        let runner = self.clone();
        web::StartCheckFeed::new(self.state.subscribe(), Arc::new(move || runner.start()))
    }
}

/// Starts the check of the service. `linkwatch run` calls it before the monitor.
pub(crate) fn spawn(cfg: &Config) -> web::StartCheckFeed {
    let own = Arc::new(cfg.clone());
    let check: CheckFn = Arc::new(move || {
        let cfg = own.clone();
        Box::pin(async move { check::check_at_start(&cfg).await })
    });
    let runner = Runner::new(cfg, check, Duration::from_secs(web::limits::START_CHECK_TIMEOUT_S));
    runner.start();
    runner.feed()
}

/// The first journal line of a result.
fn summary_line(_ready: &Readiness) -> String {
    String::new()
}

/// The result of `check` and the advisor in the types of the web API.
fn web_check(_items: &[Item], _ready: &Readiness) -> web::StartCheck {
    web::StartCheck { level: web::CheckLevel::Go, at: chrono::Utc::now(), items: Vec::new(), lines: Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::wire::web_frontend_with;
    use lw_check::Level;
    use lw_check::readiness::{ReadyItem, ReadyLevel};
    use lw_config::IfaceConfig;
    use lw_model::{IfaceRole, Record};
    use lw_run::{Frontend, RunOpts, StartFrontend};
    use std::net::{Ipv4Addr, SocketAddr};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::{broadcast, oneshot};
    use web::{CheckLevel, LineLevel, StartCheckPhase};

    /// Longest wait for something that takes a few seconds at most.
    const PATIENCE: Duration = Duration::from_secs(20);

    /// The log lines of this thread.
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Log {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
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
        next_sample(&mut feed).await;
        next_sample(&mut feed).await;
        assert!(!monitor.is_finished(), "the monitor ended");
        let text = log.text();
        assert!(text.contains("start check: NO-GO; top action: set the ping_group_range sysctl"), "{text}");
        monitor.abort();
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
        }
        drop(release);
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
            line(Level::Fail, "", "iface wlan0 (Wifi)", "no IPv4 address", Some("enable DHCP on this interface")),
            line(Level::Warn, "", "other", "something", None),
        ];
        let got = web_check(&items, &lw_check::readiness::assess(&items, &Config::default()));
        assert_eq!((got.level, got.items.len()), (CheckLevel::Go, 0));
        let lines: Vec<_> = got.lines.iter().map(|l| (l.level, l.name.as_str(), l.fix.as_deref())).collect();
        let want = [(LineLevel::Fail, "iface wlan0 (Wifi)", Some("enable DHCP on this interface")), (LineLevel::Warn, "other", None)];
        assert_eq!(lines, want);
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
