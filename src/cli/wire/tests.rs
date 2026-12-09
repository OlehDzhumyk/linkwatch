//! The run-web seam as the binary wires it: the real monitor and the real web frontend.

use super::web_frontend;
use lw_config::{Config, IfaceConfig};
use lw_model::{IfaceRole, Record};
use lw_run::{Frontend, RunOpts, StartFrontend};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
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

    fn lines_with(&self, part: &str) -> Vec<String> {
        String::from_utf8_lossy(&self.0.lock().unwrap()).lines().filter(|l| l.contains(part)).map(str::to_string).collect()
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
