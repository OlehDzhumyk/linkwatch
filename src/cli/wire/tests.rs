//! The run-web seam as the binary wires it: the real monitor and the real web frontend.

use super::{guests_store, home_store, read_guests, web_frontend};
use crate::cli::test_log::Log;
use lw_config::{Config, IfaceConfig};
use lw_model::{IfaceRole, Record};
use lw_run::{Frontend, RunOpts, StartFrontend};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, oneshot};

/// Longest wait for something the monitor does within a few seconds.
const PATIENCE: Duration = Duration::from_secs(20);

/// A data folder that is removed at the end of the test.
struct DataDir(PathBuf);

impl DataDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("linkwatch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Probes the loopback interface only. No task of this config blocks a thread, so the test may
/// abort the monitor.
fn loopback_config(data_dir: &Path) -> Config {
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

/// Waits for the next measurement of the monitor.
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

// One thread (the default of `tokio::test`): every task logs into the capture of this thread.
#[tokio::test]
async fn fs_e03_a_taken_web_port_is_logged_once_and_the_monitor_runs_on() {
    let log = Log::default();
    let _capture = log.capture();
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let data = DataDir::new("busy-port");
    let mut cfg = loopback_config(&data.0);
    cfg.web.listen = Some(taken.local_addr().unwrap());

    // The real frontend, watched: the live feed, and the moment its task ends.
    let web = web_frontend(&cfg);
    let (feed_tx, feed_rx) = oneshot::channel();
    let (ended_tx, ended_rx) = oneshot::channel();
    let frontend: StartFrontend = Box::new(move |f: Frontend| {
        let _ = feed_tx.send(f.live.feed.subscribe());
        let task = web(f);
        tokio::spawn(async move {
            task.await.unwrap();
            let _ = ended_tx.send(());
        })
    });
    let monitor = tokio::spawn(lw_run::run(cfg.clone(), RunOpts::default(), Some(frontend)));
    let feed = feed_rx.await.unwrap();
    tokio::time::timeout(PATIENCE, ended_rx).await.expect("the web frontend did not give up").unwrap();

    // Two measurements after the web gave up: the monitor goes on.
    let mut feed = feed.resubscribe();
    next_sample(&mut feed).await;
    next_sample(&mut feed).await;
    assert!(!monitor.is_finished(), "the monitor ended");

    let errors = log.lines_with("web UI not available");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains(&format!("cannot listen on {}", taken.local_addr().unwrap())), "{errors:?}");
    monitor.abort();
}

/// Task 0830: the start of the web server is over when it listens or gave up, not before. One thread:
/// the wait ends only after the server task did its step, so its log line is there.
#[tokio::test]
async fn the_start_is_over_when_the_web_server_listens_or_gave_up() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    for (listen, line) in [("127.0.0.1:0".parse().unwrap(), "web: UI on port "), (taken.local_addr().unwrap(), "web UI not available")] {
        let log = Log::default();
        let _capture = log.capture();
        let data = DataDir::new("start-over");
        let mut cfg = loopback_config(&data.0);
        cfg.web.listen = Some(listen);
        let (starting, start) = lw_run::SurfaceStart::begin();
        let (stop_tx, stop) = tokio::sync::watch::channel(false);
        let (control, _commands) = lw_run::control::channel();
        let server =
            web_frontend(&cfg)(Frontend { live: Default::default(), data_dir: data.0.clone(), site: None, control, stop, starting });
        start.over().await;
        assert_eq!(log.lines_with(line).len(), 1, "{line}: {}", log.text());
        let _ = stop_tx.send(true);
        server.abort();
    }
}

/// Task 0830: the service takes the port of the config itself, as in real use (the other tests hold it),
/// and a port that was busy at the start stays without a server also when it is free again. A command
/// then names this cause, and the monitor measures.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn the_service_takes_its_port_or_a_command_says_that_it_was_busy() {
    use crate::cli::{web_approve, web_down, web_open};
    let log = Log::default();
    let _capture = log.capture();
    let data = DataDir::new("own-port");
    let mut cfg = loopback_config(&data.0);
    cfg.web.token = Some("config-token-0123456789".into());
    cfg.web.listen = Some("127.0.0.1:0".parse().unwrap());
    let monitor = tokio::spawn(lw_run::run(cfg.clone(), RunOpts::default(), Some(web_frontend(&cfg))));
    assert!(log.holds("web: UI on port ", PATIENCE).await, "no web server: {}", log.text());
    let line = log.lines_with("web: UI on port ").remove(0);
    let port = line.split("web: UI on port ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    web_server_answers((Ipv4Addr::LOCALHOST, port).into()).await;
    monitor.abort();
    let _ = monitor.await;

    // The socket holds the port but never listens: busy for the service, silent for the command.
    let (_other, addr) = web_approve::test_util::port_without_listener();
    let data = DataDir::new("was-busy");
    cfg.data_dir = data.0.clone();
    cfg.web.listen = Some(addr);
    let (feed_tx, feed_rx) = oneshot::channel();
    let web = web_frontend(&cfg);
    let frontend: StartFrontend = Box::new(move |f: Frontend| {
        let _ = feed_tx.send(f.live.feed.subscribe());
        web(f)
    });
    let monitor = tokio::spawn(lw_run::run(cfg.clone(), RunOpts::default(), Some(frontend)));
    let mut feed = feed_rx.await.unwrap();
    assert!(log.holds("web UI not available", PATIENCE).await, "the port was not busy: {}", log.text());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = web_open::run(&cfg.web, &web_approve::Host::real(&data.0), &mut out, &mut err);
    assert!(!ok);
    assert_eq!(String::from_utf8(err).unwrap(), format!("{}\n", web_down::not_listening(addr)));
    next_sample(&mut feed).await;
    monitor.abort();
}

/// Waits until the web server of linkwatch answers on `addr`, where a listener is open already: one
/// question waits up to 1 s for its answer. No listener, or another answer, is a failure at once.
#[cfg(target_os = "linux")]
async fn web_server_answers(addr: std::net::SocketAddr) {
    use lw_check::web_access::{UiAnswer, ui_answers};
    let up = async {
        loop {
            match tokio::task::spawn_blocking(move || ui_answers(addr)).await.unwrap() {
                UiAnswer::Linkwatch => return,
                UiAnswer::Unknown => {}
                wrong @ (UiAnswer::Other | UiAnswer::Nothing) => panic!("the web server of the service ended: {wrong:?}"),
            }
        }
    };
    tokio::time::timeout(PATIENCE, up).await.expect("the web server of the service does not answer");
}

/// Task 0575: a command and the real service, as after a normal install (`0.0.0.0`). The server
/// keeps the connection open after the marker question, the kernel shows the user of the service
/// behind it, and the request with the token gets its answer on the same connection.
/// Task 0828: the test holds the port from the start. A port that was free on `127.0.0.1` can be
/// taken on `0.0.0.0`, for example by a command of another test (`own_source`).
#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn the_commands_reach_the_running_service() {
    use crate::cli::web_token::Io;
    use crate::cli::{web_approve, web_guests, web_home, web_open};
    let data = web_approve::test_util::memory_dir();
    let mut cfg = loopback_config(data.path());
    let held = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
    let listen = held.local_addr().unwrap();
    let port = listen.port();
    cfg.web.listen = Some(listen);
    cfg.web.token = Some("config-token-0123456789".into());
    let web = super::web_frontend_on(&cfg, None, held);
    let monitor = tokio::spawn(lw_run::run(cfg.clone(), RunOpts::default(), Some(web)));
    web_server_answers(listen).await;

    type Command = fn(&lw_config::Web, &web_approve::Host, &mut Vec<u8>, &mut Vec<u8>) -> bool;
    let link = format!("  http://127.0.0.1:{port}/open?code=");
    // Home mode over 127.0.0.1 reads the networks of this host: a container has no home, so only the state.
    fn home(w: &lw_config::Web, a: &web_home::Action, h: &web_approve::Host, o: &mut Vec<u8>, e: &mut Vec<u8>) -> bool {
        web_home::run(w, a, h, &mut Io { out: o, err: e, input: &mut std::io::empty() })
    }
    let rows: [(Command, &str); 6] = [
        (|w, h, o, e| web_open::run(w, h, o, e), &link),
        (|w, h, o, e| web_approve::run(w, None, h, o, e), "No browser waits for approval"),
        (|w, h, o, e| web_guests::list(w, web_guests::Show::All, h, o, e), "No device has its own sign-in yet"),
        (|w, h, o, e| web_guests::revoke(w, &web_guests::Revoke::All, h, o, e), "Revoked every device"),
        (|w, h, o, e| home(w, &web_home::Action::Show, h, o, e), "Home mode is off."),
        (|w, h, o, e| home(w, &web_home::Action::Off, h, o, e), "Home mode is off."),
    ];
    for (command, want) in rows {
        let (web, host) = (cfg.web.clone(), web_approve::Host::real(data.path()));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let ok = tokio::task::block_in_place(|| command(&web, &host, &mut out, &mut err));
        assert!(ok && String::from_utf8_lossy(&out).contains(want), "{want}: {}", String::from_utf8_lossy(&err));
    }
    monitor.abort();
}

/// Task 0556: the web layer logs why a guests file is not valid. The file is in the data dir.
#[test]
fn a_bad_guests_file_is_named_without_the_data_dir() {
    let data = DataDir::new("bad-guests");
    let path = lw_config::guests::path(&data.0);
    std::fs::write(&path, "no toml").unwrap();
    let lw_web::GuestsRead::Bad(why) = read_guests(&path) else { panic!("the file is not bad") };
    let name = path.file_name().unwrap().to_str().unwrap();
    assert!(why.starts_with(name) && !why.contains("linkwatch-bad-guests"), "{why}");
}

/// Task 0570: the same for the record of the home network. A good record goes through unchanged.
#[test]
fn a_home_file_goes_through_the_web_layer_and_a_bad_one_is_named_without_the_data_dir() {
    let data = DataDir::new("bad-home");
    let store = home_store(&data.0, 1800);
    let text = include_str!("../../../testdata/compat/web-home-v1.toml");
    let write = |text: &str| {
        std::fs::write(&store.path, text).unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&store.path, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
    };
    write(text);
    let lw_web::HomeRead::Good(record) = (store.read)(&store.path) else { panic!("the file is bad") };
    assert!(record == lw_config::home::parse(text).unwrap());
    std::fs::remove_file(&store.path).unwrap();
    (store.write)(&store.path, &record).unwrap();
    assert_eq!(std::fs::read_to_string(&store.path).unwrap(), text);
    // The clock of the facts (`HomeFacts::read_boot_ns`), and the period of the scans.
    assert!((store.boot_ns)().abs_diff(lw_run::boot_ns()) < 5_000_000_000 && (store.boot_ns)() > 0);
    assert_eq!(store.scan_s, 1800);
    assert!(store.route.is_some(), "without the lookup nobody gets in without a key (task 0576)");
    let why = (store.write)(&data.0.join("none").join("web-home.toml"), &record).unwrap_err();
    assert!(!why.contains("linkwatch-bad-home"), "{why}");
    write("ssids = \"TestNet\"");
    let lw_web::HomeRead::Bad(why) = (store.read)(&store.path) else { panic!("the file is not bad") };
    assert!(why.starts_with("web-home.toml") && !why.contains("linkwatch-bad-home") && !why.contains("TestNet"), "{why}");
}

/// Task 0565: the seam between the file and the web layer drops no field and changes no kind. The
/// file has one key of each kind and every optional field.
#[test]
fn a_key_file_goes_through_the_web_layer_unchanged() {
    let data = DataDir::new("key-kinds");
    let store = guests_store(&data.0);
    let text = include_str!("../../../testdata/compat/web-guests-v2.toml");
    std::fs::write(&store.path, text).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&store.path, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
    let lw_web::GuestsRead::Good(list) = (store.read)(&store.path) else { panic!("the file is bad") };
    let kinds: Vec<_> = list.entries.iter().map(|e| e.kind).collect();
    assert_eq!(kinds, [lw_web::KeyKind::Host, lw_web::KeyKind::Full, lw_web::KeyKind::View]);
    (store.check)(&list).unwrap();
    std::fs::remove_file(&store.path).unwrap();
    (store.write)(&store.path, &list).unwrap();
    assert_eq!(std::fs::read_to_string(&store.path).unwrap(), text);
}

/// Task 0469: another test thread can call a log line first (a test without a capture). The
/// capture must still get that line when its own thread calls it.
#[test]
fn a_line_called_first_by_another_thread_is_captured() {
    fn line() {
        tracing::info!("first called by another thread");
    }
    let log = Log::default();
    let _capture = log.capture();
    std::thread::spawn(line).join().unwrap();
    line();
    assert_eq!(log.lines_with("first called by another thread").len(), 1, "the line is missing");
}
