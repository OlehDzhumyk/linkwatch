//! Session switching in-process: the same process closes a session and opens the next one.

use super::*;
use crate::config::IfaceConfig;
use crate::model::Stream;
use crate::session_choice::{changed_sections, same_measurement};
use std::path::Path;
use tokio::sync::{broadcast, oneshot};

fn test_config(data_dir: &Path) -> Config {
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
    cfg.web.enabled = false;
    cfg.intervals.scan_s = 0;
    cfg.intervals.host_s = 0;
    cfg
}

async fn wait_session(live: &Live, not: Option<&str>) -> SessionMeta {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(m) = live.read(|s| s.session.clone())
            && not != Some(m.session.as_str())
        {
            return m;
        }
        assert!(tokio::time::Instant::now() < deadline, "no session started");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn stop_reasons(dir: &Path) -> Vec<String> {
    store::read::iter(dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::Stop { reason }) => Some(reason),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn switch_session_without_restart() {
    let d = tempfile::tempdir().unwrap();
    let cfg = test_config(d.path());
    let live = Live::new();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let opts = RunOpts { point: Some("Hall".into()), ..Default::default() };
    let run = tokio::spawn(run_with(cfg.clone(), opts, live.clone(), (ctl.clone(), ctl_rx), stop_rx, None));
    let first = wait_session(&live, None).await;
    assert_eq!(first.point.as_deref(), Some("Hall"));
    let mut feed = live.feed.subscribe();

    // Free-text point (no site file), label and note.
    let req = SessionRequest { point: Some("Living room".into()), label: Some("night 2".into()), note: Some("door open".into()) };
    let id2 = ctl.start_session(req.clone()).await.unwrap();
    assert_ne!(id2, first.session);
    assert!(id2.ends_with("_Living_room"), "{id2}");

    // The old session was closed cleanly; the store opened the new one (lock released).
    let old_dir = d.path().join(&first.session);
    assert!(old_dir.join("summary.json").is_file());
    assert_eq!(stop_reasons(&old_dir), ["switch"]);
    let m = live.read(|s| s.session.clone()).unwrap();
    assert_eq!((m.session.as_str(), m.note.as_deref()), (id2.as_str(), Some("door open")));
    let meta: SessionMeta = serde_json::from_slice(&std::fs::read(d.path().join(&id2).join("meta.json")).unwrap()).unwrap();
    assert_eq!(meta.label.as_deref(), Some("night 2"));
    // The same feed carries the records of the new session.
    let got = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Ok(env) = feed.recv().await
                && matches!(env.rec, Record::Event(EventKind::Start { .. }))
            {
                return;
            }
        }
    })
    .await;
    assert!(got.is_ok(), "no start event on the live feed");

    // The choice is persisted.
    assert_eq!(control::load(d.path()), Some(req.clone()));

    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();
    assert_eq!(stop_reasons(&d.path().join(&id2)), ["test"]);

    // Restart without flags: control.json wins over the config and the session continues.
    let mut cfg2 = cfg.clone();
    cfg2.site.point = Some("Config point".into());
    let live = Live::new();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let run = tokio::spawn(run_with(cfg2.clone(), RunOpts::default(), live.clone(), (ctl.clone(), ctl_rx), stop_rx, None));
    let again = wait_session(&live, None).await;
    assert_eq!(again.point.as_deref(), Some("Living room"));
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();
    // config changed (site.point), so this is a new session at the persisted point
    assert_ne!(again.session, first.session);

    // Command-line flags win over control.json.
    let live = Live::new();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let opts = RunOpts { point: Some("Cli point".into()), ..Default::default() };
    let run = tokio::spawn(run_with(cfg2, opts, live.clone(), (ctl, ctl_rx), stop_rx, None));
    let cli = wait_session(&live, None).await;
    assert_eq!(cli.point.as_deref(), Some("Cli point"));
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn restart_continues_the_switched_session() {
    let d = tempfile::tempdir().unwrap();
    let cfg = test_config(d.path());
    let live = Live::new();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let run = tokio::spawn(run_with(cfg.clone(), RunOpts::default(), live.clone(), (ctl.clone(), ctl_rx), stop_rx, None));
    let first = wait_session(&live, None).await;
    assert_eq!(first.point, None);
    let id2 = ctl.start_session(SessionRequest { point: Some("Desk".into()), ..Default::default() }).await.unwrap();
    // Let the heartbeat of the new session reach the disk.
    tokio::time::sleep(Duration::from_millis(500)).await;
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();

    let live = Live::new();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let run = tokio::spawn(run_with(cfg, RunOpts::default(), live.clone(), (ctl, ctl_rx), stop_rx, None));
    let again = wait_session(&live, None).await;
    assert_eq!(again.session, id2, "same point, label, note and config: the session continues");
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();
}

/// Waits for the next measurement on the live feed.
async fn next_sample(feed: &mut broadcast::Receiver<Arc<Envelope>>) {
    let sample = async { while !matches!(feed.recv().await.expect("the monitor stopped").rec, Record::Sample(_)) {} };
    tokio::time::timeout(Duration::from_secs(20), sample).await.expect("the monitor records no sample");
}

/// What the surface finds on disk at the moment `run` tells it to stop.
#[derive(Debug)]
struct AtStop {
    session: String,
    summary_written: bool,
    stop_reasons: Vec<String>,
    samples: usize,
}

/// A surface that reports [`AtStop`] and then ends only when the test releases it.
fn watching_frontend(seen: oneshot::Sender<AtStop>, release: oneshot::Receiver<()>) -> StartFrontend {
    Box::new(move |mut f: Frontend| {
        tokio::spawn(async move {
            let _ = f.stop.wait_for(|v| *v).await;
            let session = f.live.read(|s| s.session.clone()).unwrap().session;
            let dir = f.data_dir.join(&session);
            let _ = seen.send(AtStop {
                summary_written: dir.join("summary.json").is_file(),
                stop_reasons: stop_reasons(&dir),
                samples: store::read::iter(&dir, Stream::Samples).count(),
                session,
            });
            let _ = release.await;
        })
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_surface_stops_only_after_the_store_is_closed() {
    let d = tempfile::tempdir().unwrap();
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let (seen_tx, mut seen) = oneshot::channel();
    let (release, released) = oneshot::channel();
    let surface = Some(watching_frontend(seen_tx, released));
    let run = tokio::spawn(run_with(test_config(d.path()), RunOpts::default(), live, (ctl.clone(), ctl_rx), stop_rx, surface));
    next_sample(&mut feed).await;

    // A session switch closes a store, but the surface lives on.
    let second = ctl.start_session(SessionRequest { point: Some("Desk".into()), ..Default::default() }).await.unwrap();
    next_sample(&mut feed.resubscribe()).await;
    assert!(seen.try_recv().is_err(), "the surface was told to stop at a session switch");

    stop_tx.send("test").await.unwrap();
    let at_stop = tokio::time::timeout(Duration::from_secs(20), &mut seen).await.expect("the surface got no stop").unwrap();
    assert_eq!(at_stop.session, second);
    assert!(at_stop.summary_written, "the surface stopped before summary.json: {at_stop:?}");
    assert_eq!(at_stop.stop_reasons, ["test"], "the surface stopped before the stop event was on disk");
    assert!(at_stop.samples >= 1, "{at_stop:?}");

    // `run` waits for the surface to end.
    assert!(!run.is_finished(), "run returned before the surface ended");
    release.send(()).unwrap();
    run.await.unwrap().unwrap();
}

#[test]
fn upgrade_defaults_do_not_split_a_session() {
    use serde_json::json;
    let old = json!({"interfaces": [{"name": "wlo1"}], "targets": {"internet": ["1.1.1.1"]}, "intervals": {"probe_ms": 1000, "host_s": 10}, "classify": {"debounce": 3}, "speed": {"interval_min": 60}});
    // New package: lighter speed tests, a new [advisor] section, another host interval.
    let new = json!({"interfaces": [{"name": "wlo1"}], "targets": {"internet": ["1.1.1.1"]}, "intervals": {"probe_ms": 1000, "host_s": 30}, "classify": {"debounce": 3}, "speed": {"interval_min": 360}, "advisor": {"accept": []}});
    assert!(same_measurement(&old, &new));
    assert_eq!(changed_sections(&old, &new), ["advisor", "intervals", "speed"]);
    // A different probe interval or target changes what a sample means.
    let mut faster = new.clone();
    faster["intervals"]["probe_ms"] = json!(500);
    assert!(!same_measurement(&old, &faster));
    let mut other = new.clone();
    other["targets"]["internet"] = json!(["9.9.9.9"]);
    assert!(!same_measurement(&old, &other));
}

/// Waits for the observation queue of the session `id`'s target watch.
async fn watch_of(p: &Process, id: &str) -> mpsc::Sender<target_watch::Observation> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        if p.live.read(|s| s.session.as_ref().map(|m| m.session.clone())).as_deref() == Some(id)
            && let Some(tx) = p.watch_tap.get()
        {
            return tx;
        }
        assert!(tokio::time::Instant::now() < deadline, "no target watch in session {id}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn gateway_read(mac: &str) -> target_watch::Observation {
    target_watch::Observation::Gateway {
        iface: "lo".into(),
        ip: "192.0.2.1".parse().ok(),
        mac: Some(mac.into()),
        subnet: Some("192.0.2.0/24".into()),
    }
}

/// (e) A path confirmed on another network ends the session with `network_changed` and a
/// `network_change` event; the run opens a new session at once with the same point, label and
/// note, and the new session names the old one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_network_change_splits_the_session() {
    let d = tempfile::tempdir().unwrap();
    let cfg = Arc::new(test_config(d.path()));
    let live = Live::new();
    let p = Arc::new(Process::new(cfg.clone(), resolve_ifaces(&cfg), live.clone()));
    let (_ctl, mut ctl_rx) = control::channel();
    let (stop_tx, mut stop_rx) = mpsc::channel(1);
    let params = SessionRequest { point: Some("Hall".into()), label: Some("night".into()), note: Some("door open".into()) };
    let run = {
        let (p, params) = (p.clone(), params.clone());
        tokio::spawn(async move { session_loop(&p, params, false, &mut stop_rx, &mut ctl_rx).await })
    };
    let first = wait_session(&live, None).await;
    let tx = watch_of(&p, &first.session).await;
    // The first read fills the empty gateway fields of `lo`; two reads of another router split.
    for mac in ["02:00:00:00:00:01", "02:00:00:00:00:02", "02:00:00:00:00:02"] {
        tx.send(gateway_read(mac)).await.unwrap();
    }
    let second = wait_session(&live, Some(&first.session)).await;
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();

    let old_dir = d.path().join(&first.session);
    assert_eq!(stop_reasons(&old_dir), ["network_changed"]);
    let changes: Vec<NetworkChange> = store::read::iter(&old_dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::NetworkChange(c)) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(changes, [NetworkChange { iface: "lo".into(), step: TargetStep::GatewayMac }]);
    assert_eq!((&second.point, &second.label, &second.note), (&params.point, &params.label, &params.note));
    let notes: Vec<String> = store::read::iter(&d.path().join(&second.session), Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::Note { text }) => Some(text),
            _ => None,
        })
        .collect();
    assert!(notes.iter().any(|n| n.contains(&first.session) && n.contains("lo")), "{notes:?}");
}
