//! Task 0326 round 2b reject (d), review r1 f2/f3: the run loop makes no host-late tick while the
//! heavy queue rebuilds the analysis window of a multi-day session, and the rebuild runs on the
//! thread of the queue, not on the thread of the request (ADR 0013 D5 rules 8 and 9).

use crate::config::{Config, IfaceConfig};
use crate::model::{Envelope, IfaceRole, LinkState, PathState, Record, SCHEMA_VERSION, Stream};
use crate::{RunOpts, control, heavy_queue, live::Live, store};
use chrono::{DateTime, Duration as Dur, NaiveDate, Utc};
use lw_session::windowed::WindowedSession;
use std::io::Write;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};

/// Days of the synthetic session that the window rebuild reads (2 paths, 1 s ticks).
const DAYS: i64 = 2;

fn config(data_dir: &Path) -> Config {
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

fn sample(iface: &str, role: IfaceRole, bad: bool) -> Record {
    let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let s = serde_json::json!({
        "iface": iface, "role": role, "link": link,
        "gw": {"ok": !bad, "rtt_ms": 2.0}, "net": {"ok": if bad { 0 } else { 3 }, "of": 3, "rtt_ms": 15.0},
        "rx_delta": 0, "tx_delta": 0, "speedtest_active": false,
        "state": if bad { PathState::LanDown } else { PathState::Ok },
    });
    Record::Sample(serde_json::from_value(s).unwrap())
}

/// A session of [`DAYS`] days in the stored format: Wi-Fi and Ethernet every second, the Wi-Fi
/// path down for 20 s in each hour. Ends at the start of `today`.
fn synthetic_session(data: &Path, today: NaiveDate) -> PathBuf {
    let start: DateTime<Utc> = (today - Dur::days(DAYS)).and_hms_opt(0, 0, 0).unwrap().and_utc();
    let dir = data.join("synthetic");
    std::fs::create_dir_all(&dir).unwrap();
    let meta = serde_json::json!({"v": 1, "session": "synthetic", "started": start, "host": "synth", "version": "0.0.0", "config": {}});
    std::fs::write(dir.join(store::META_FILE), meta.to_string()).unwrap();
    let mut seq = 0;
    for day in 0..DAYS {
        let d = (start + Dur::days(day)).date_naive();
        let mut out = std::io::BufWriter::new(std::fs::File::create(dir.join(store::stream_file_name(Stream::Samples, d))).unwrap());
        for s in day * 86_400..(day + 1) * 86_400 {
            let ts = start + Dur::seconds(s);
            for rec in [sample("wlo1", IfaceRole::Wifi, s % 3600 < 20), sample("eth0", IfaceRole::Ethernet, false)] {
                seq += 1;
                let env = Envelope { v: SCHEMA_VERSION, run: "synth".into(), seq, ts, mono_ns: 0, rec };
                writeln!(out, "{}", serde_json::to_string(&env).unwrap()).unwrap();
            }
        }
        out.flush().unwrap();
    }
    dir
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_window_rebuild_on_the_heavy_queue_makes_no_host_late_tick() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let today = Utc::now().date_naive();
    let big = synthetic_session(other.path(), today);
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let run = tokio::spawn(crate::run_with(config(d.path()), RunOpts::default(), live.clone(), (ctl, ctl_rx), stop_rx, None));
    samples(&mut feed, 3).await;
    let session = live.read(|s| s.session.clone()).expect("a session").session;

    // The real caller of the web report: the window of the big session, built through the queue of
    // the process; the job notes the thread it ran on.
    let queue = heavy_queue::shared().unwrap();
    let ran_on = Arc::new(Mutex::new(None::<String>));
    let submit: lw_session::windowed::Submit = {
        let ran_on = ran_on.clone();
        Arc::new(move |job| {
            let ran_on = ran_on.clone();
            queue.submit(Box::new(move || {
                *ran_on.lock().unwrap() = std::thread::current().name().map(str::to_string);
                job();
            }))
        })
    };
    let request = tokio::task::spawn_blocking(move || {
        let mut w = WindowedSession::new(&big, 7, submit);
        w.report_at(Utc::now()).map(|r| r.episodes.len())
    });
    let episodes = tokio::time::timeout(Duration::from_secs(600), request).await.expect("the rebuild ended").unwrap().unwrap();
    assert_eq!(ran_on.lock().unwrap().as_deref(), Some("lw-heavy"), "the window was built off the heavy queue");
    assert!(episodes >= 40, "the rebuild read the whole window: {episodes} episodes");
    samples(&mut feed, 2).await;
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();

    let mut track = lw_core::classify::LateTrack::default();
    let mut ticks = 0;
    for env in store::read::iter(&d.path().join(&session), Stream::Samples) {
        let Record::Sample(s) = &env.rec else { continue };
        let (late, _) = track.feed(s, 1.0);
        assert!(!late.overrun && !late.after_long_run, "a host-late tick at {:?} while the queue worked", s.t);
        ticks += 1;
    }
    assert!(ticks >= 5, "{ticks} ticks");
}
