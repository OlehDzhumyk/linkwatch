//! Task 0326 round 2b reject (d): the run loop makes no host-late tick while the heavy queue
//! rebuilds the analysis window (ADR 0013 D5 rule 8: the rebuild never runs on the tick task).

use crate::config::{Config, IfaceConfig};
use crate::model::{Envelope, IfaceRole, Record, Stream};
use crate::{RunOpts, control, heavy_queue, live::Live, store};
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, oneshot};

/// Rebuilds of the window in the one job: enough to keep the queue thread busy over many ticks.
const REBUILDS: usize = 40;

fn config(data_dir: &std::path::Path) -> Config {
    let mut cfg = Config {
        data_dir: data_dir.to_path_buf(),
        interfaces: vec![IfaceConfig { name: "lo".into(), role: Some(IfaceRole::Ethernet) }],
        ..Default::default()
    };
    cfg.targets.isp_hop_auto = false;
    cfg.targets.internet = vec![Ipv4Addr::LOCALHOST.into()];
    cfg.targets.tcp = Vec::new();
    cfg.targets.dns_servers = vec![Ipv4Addr::LOCALHOST.into()];
    (cfg.speed.enabled, cfg.router.enabled, cfg.web.enabled) = (false, false, false);
    (cfg.intervals.scan_s, cfg.intervals.host_s) = (0, 0);
    // Continuous mode: the window exists (7 days).
    cfg.storage.retention.max_age_days = 30;
    cfg
}

/// Waits for `n` more samples on the live feed.
async fn samples(feed: &mut broadcast::Receiver<Arc<Envelope>>, n: usize) {
    let mut got = 0;
    let wait = async {
        while got < n {
            match feed.recv().await {
                Ok(env) if matches!(env.rec, Record::Sample(_)) => got += 1,
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("the feed closed"),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(30), wait).await.expect("no samples");
}

/// The heavy job: the window of the running session rebuilt [`REBUILDS`] times, as the web report
/// does on a new day.
fn rebuild_job(dir: std::path::PathBuf, done: oneshot::Sender<usize>) -> heavy_queue::Job {
    Box::new(move || {
        let today = chrono::Utc::now().date_naive();
        let built = (0..REBUILDS)
            .filter_map(|_| lw_session::LiveSession::open_from(&dir, lw_session::LoadOpts::default(), Some(today)).ok())
            .map(|mut l| {
                l.refresh();
                l.report().report.ifaces.len()
            })
            .filter(|n| *n > 0)
            .count();
        let _ = done.send(built);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_window_rebuild_on_the_heavy_queue_makes_no_host_late_tick() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let run = tokio::spawn(crate::run_with(config(d.path()), RunOpts::default(), live.clone(), (ctl, ctl_rx), stop_rx, None));
    samples(&mut feed, 3).await;
    let session = live.read(|s| s.session.clone()).expect("a session").session;
    let dir = d.path().join(&session);
    let analysis = heavy_queue::installed().expect("run_with installs the queue");
    assert_eq!(lw_session::window::window_days(&analysis.retention, analysis.mem_total).map(|d| d >= 3), Some(true));
    let (done_tx, done) = oneshot::channel();
    assert!(analysis.queue.submit(rebuild_job(dir.clone(), done_tx)));
    let built = tokio::time::timeout(Duration::from_secs(120), done).await.expect("the rebuild ended").unwrap();
    assert_eq!(built, REBUILDS, "every rebuild made a report");
    samples(&mut feed, 2).await;
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();

    let mut track = lw_core::classify::LateTrack::default();
    let mut ticks = 0;
    for env in store::read::iter(&dir, Stream::Samples) {
        let Record::Sample(s) = &env.rec else { continue };
        let (late, _) = track.feed(s, 1.0);
        assert!(!late.overrun && !late.after_long_run, "a host-late tick at {:?} while the queue worked", s.t);
        ticks += 1;
    }
    assert!(ticks >= 5, "{ticks} ticks");
}
