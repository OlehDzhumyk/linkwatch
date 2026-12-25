//! Session switching in-process: the same process closes a session and opens the next one.

use super::*;
use crate::config::IfaceConfig;
use crate::model::Stream;
use crate::session_choice::{changed_sections, same_measurement};
use std::path::Path;
use tokio::sync::{broadcast, oneshot};

mod echo_stamps;
mod fs_c05_probe_rate;
mod fs_e01_task_restart;
mod fs_e05_upgrade_restart;
mod hot_add_run;
mod hot_add_targets;
mod hot_add_wifi;
mod meta_fill;
mod ready_after_web;
mod session_log;
mod site_log;

fn test_config(data_dir: &Path) -> Config {
    let mut cfg = Config {
        data_dir: data_dir.to_path_buf(),
        interfaces: vec![IfaceConfig { name: "lo".into(), role: Some(IfaceRole::Ethernet) }],
        ..Default::default()
    };
    cfg.targets.isp_hop_auto = false;
    cfg.targets.internet = vec![Ipv4Addr::LOCALHOST.into()];
    cfg.targets.tcp = Vec::new();
    cfg.targets.internet6 = Vec::new();
    cfg.targets.tcp6 = Vec::new();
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
    let _desk = crate::desk_lock::own_desk().await;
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
    let _desk = crate::desk_lock::own_desk().await;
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
    let _desk = crate::desk_lock::own_desk().await;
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
    // A stored configuration is complete: the package wrote every key it knew (`config_json`).
    let old = config_json(&test_config(Path::new("/data")));
    // New package: lighter speed tests, a new [advisor] section, another host interval.
    let mut new = old.clone();
    new["intervals"]["host_s"] = json!(old["intervals"]["host_s"].as_u64().unwrap() + 20);
    new["speed"]["interval_min"] = json!(old["speed"]["interval_min"].as_u64().unwrap() + 60);
    new["advisor"]["accept"] = json!(["wifi_not_connected"]);
    assert!(same_measurement(&old, &new));
    assert_eq!(changed_sections(&old, &new), ["advisor", "intervals", "speed"]);

    // (stored, now) pairs. Only a key of the explicit list may be absent in the stored config.
    let without = |key: &str| {
        let mut c = old.clone();
        c["targets"].as_object_mut().unwrap().remove(key).expect("a key of this package");
        c
    };
    let with = |pointer: &str, v: serde_json::Value| {
        let mut c = old.clone();
        *c.pointer_mut(pointer).unwrap() = v;
        c
    };
    let mut unknown = old.clone();
    unknown["targets"]["ping6"] = json!(true);
    #[rustfmt::skip]
    let rows: Vec<(&str, serde_json::Value, serde_json::Value, bool)> = vec![
        // Task 0462: a session stored before IPv6 probing does not continue under it (reject 2).
        ("meta without targets.ipv6, now the default auto: new session", without("ipv6"), old.clone(), false),
        // Synthetic: no package wrote it (a real meta without `ipv6` has no `internet6`, `tcp6`).
        ("synthetic meta without targets.ipv6 only, now ipv6 = off: same session", without("ipv6"), with("/targets/ipv6", json!("off")), true),
        ("meta without targets.internet6 (not in the list): new session", without("internet6"), old.clone(), false),
        ("meta without targets.tcp6 (not in the list): new session", without("tcp6"), old.clone(), false),
        ("stored without targets.gateway (not in the list): new session", without("gateway"), old.clone(), false),
        ("stored with a key this package does not know: new session", unknown, old.clone(), false),
        ("a changed probe interval: new session", old.clone(), with("/intervals/probe_ms", json!(500)), false),
        ("a changed target: new session", old.clone(), with("/targets/internet", json!(["9.9.9.9"])), false),
        ("a changed debounce: new session", old.clone(), with("/classify/debounce_s", json!(5.0)), false),
    ];
    for (case, stored, now, same) in rows {
        assert_eq!(same_measurement(&stored, &now), same, "{case}");
    }
    // A continued session gets no "config changed: targets" note for a key of the list (review 0480 r1 f2).
    let off = with("/targets/ipv6", json!("off"));
    assert_eq!(changed_sections(&without("ipv6"), &off), Vec::<String>::new(), "meta without targets.ipv6, now off");
}

/// Waits up to 15 s for `f` to give a value, looking every 50 ms.
async fn poll_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let mut every = tokio::time::interval(Duration::from_millis(50));
    let found = async {
        loop {
            every.tick().await;
            if let Some(v) = f() {
                return v;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(15), found).await.unwrap_or_else(|_| panic!("{what}"))
}

fn current_session(p: &Process) -> Option<String> {
    p.live.read(|s| s.session.as_ref().map(|m| m.session.clone()))
}

/// Waits for the observation queue of the session `id`'s target watch.
async fn watch_of(p: &Process, id: &str) -> mpsc::Sender<target_watch::Observation> {
    poll_for(
        &format!("no target watch in session {id}"),
        || {
            if current_session(p).as_deref() == Some(id) { p.watch_tap.get() } else { None }
        },
    )
    .await
}

fn gateway_read(mac: &str) -> target_watch::Observation {
    PathTarget {
        iface: "lo".into(),
        role: IfaceRole::Ethernet,
        gateway_ip: "192.0.2.1".parse().ok(),
        gateway_mac: Some(mac.into()),
        subnet: Some("192.0.2.0/24".into()),
        ssid: None,
    }
}

/// A monitor on `lo` driven by `session_loop`, so the test reaches the target watch of each session.
struct Monitor {
    p: Arc<Process>,
    ctl: control::ControlHandle,
    stop: mpsc::Sender<&'static str>,
    run: tokio::task::JoinHandle<anyhow::Result<()>>,
}

fn start_monitor(data_dir: &Path, params: SessionRequest) -> Monitor {
    let cfg = Arc::new(test_config(data_dir));
    let p = Arc::new(Process::new(cfg.clone(), resolve_ifaces(&cfg), Live::new()));
    let (ctl, mut ctl_rx) = control::channel();
    let (stop, mut stop_rx) = mpsc::channel(1);
    let pp = p.clone();
    let run = tokio::spawn(async move { session_loop(&pp, params, false, &mut stop_rx, &mut ctl_rx).await });
    Monitor { p, ctl, stop, run }
}

/// The first read fills the empty gateway fields of `lo`; two reads of another router confirm. A
/// session that already ended has closed its queue: the rest is not sent.
async fn send_split(tx: &mpsc::Sender<target_watch::Observation>) {
    for mac in ["02:00:00:00:00:01", "02:00:00:00:00:02", "02:00:00:00:00:02"] {
        if tx.send(gateway_read(mac)).await.is_err() {
            return;
        }
    }
}

/// (e) A path confirmed on another network ends the session with `network_changed` and a
/// `network_change` event; the run opens a new session at once with the same point, label and
/// note, and the new session names the old one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_network_change_splits_the_session() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let params = SessionRequest { point: Some("Hall".into()), label: Some("night".into()), note: Some("door open".into()) };
    let m = start_monitor(d.path(), params.clone());
    let first = wait_session(&m.p.live, None).await;
    send_split(&watch_of(&m.p, &first.session).await).await;
    let second = wait_session(&m.p.live, Some(&first.session)).await;
    m.stop.send("test").await.unwrap();
    m.run.await.unwrap().unwrap();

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

/// Hard case: a control switch and a network split in the same moment. Whichever wins, nothing is
/// lost: the switch is answered and its session runs, and each closed session has one stop reason.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_switch_and_a_split_at_once_lose_nothing() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let m = start_monitor(d.path(), SessionRequest { point: Some("Hall".into()), ..Default::default() });
    let first = wait_session(&m.p.live, None).await;
    let tx = watch_of(&m.p, &first.session).await;
    let desk = SessionRequest { point: Some("Desk".into()), ..Default::default() };
    let (_, id) = tokio::join!(send_split(&tx), m.ctl.start_session(desk.clone()));
    let id = id.expect("the switch is answered");
    poll_for(&format!("the switched session {id} does not run"), || (current_session(&m.p).as_deref() == Some(id.as_str())).then_some(()))
        .await;
    m.stop.send("test").await.unwrap();
    m.run.await.unwrap().unwrap();
    let meta: SessionMeta = serde_json::from_slice(&std::fs::read(d.path().join(&id).join("meta.json")).unwrap()).unwrap();
    assert_eq!(meta.point, desk.point);
    for (dir, meta) in store::read::sessions(d.path()) {
        let reasons = stop_reasons(&dir);
        let want: &[&str] = if meta.session == id { &["test"] } else { &["switch", "network_changed"] };
        assert!(reasons.len() == 1 && want.contains(&reasons[0].as_str()), "{}: {reasons:?}", meta.session);
    }
}

/// Hard case: the run is dropped while a split is pending (one Different read). The watch goes with
/// it: its queue closes, so a producer's `try_send` fails quietly and nothing waits.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_run_dropped_while_a_split_is_pending_closes_the_watch() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let m = start_monitor(d.path(), SessionRequest::default());
    let first = wait_session(&m.p.live, None).await;
    let tx = watch_of(&m.p, &first.session).await;
    tx.send(gateway_read("02:00:00:00:00:01")).await.unwrap();
    tx.send(gateway_read("02:00:00:00:00:02")).await.unwrap();
    m.run.abort();
    assert!(m.run.await.is_err_and(|e| e.is_cancelled()));
    assert!(tokio::time::timeout(Duration::from_secs(5), tx.closed()).await.is_ok(), "the watch queue stays open");
    assert!(tx.try_send(gateway_read("02:00:00:00:00:02")).is_err());
}
