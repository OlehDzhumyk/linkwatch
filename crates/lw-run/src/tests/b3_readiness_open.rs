//! Task 0481 f8 and f2: the readiness that a session writes when it opens. A session that a start
//! or a switch opens writes the newest level of the process next to `Start`; a session that a
//! network change opens writes none and waits for a check of its own.

use super::*;
use crate::model::Stream;
use crate::model::daily_summary::DailyCanary;
use std::path::Path;
use tokio::sync::oneshot;

/// Longest wait for a thing that takes a few seconds at most.
pub(super) const PATIENCE: Duration = Duration::from_secs(15);

/// A monitor on `lo` with no slow task (as `tests::test_config`).
pub(super) fn lo_config(data_dir: &Path) -> Config {
    let mut cfg = Config {
        data_dir: data_dir.to_path_buf(),
        interfaces: vec![config::IfaceConfig { name: "lo".into(), role: Some(IfaceRole::Ethernet) }],
        ..Default::default()
    };
    cfg.targets.isp_hop_auto = false;
    cfg.targets.internet = vec![Ipv4Addr::LOCALHOST.into()];
    cfg.targets.tcp = Vec::new();
    cfg.targets.dns_servers = vec![Ipv4Addr::LOCALHOST.into()];
    (cfg.speed.enabled, cfg.router.enabled, cfg.web.enabled) = (false, false, false);
    (cfg.intervals.scan_s, cfg.intervals.host_s) = (0, 0);
    cfg
}

/// Polls `f` every 50 ms until it gives a value; panics with `what` after [`PATIENCE`].
pub(super) async fn poll_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let mut every = tokio::time::interval(Duration::from_millis(50));
    let found = async {
        loop {
            every.tick().await;
            if let Some(v) = f() {
                return v;
            }
        }
    };
    tokio::time::timeout(PATIENCE, found).await.unwrap_or_else(|_| panic!("{what}"))
}

/// The session of `live` once it is not `not`.
pub(super) async fn session_after(live: &Live, not: Option<&str>) -> String {
    poll_for("no new session", || live.read(|s| s.session.as_ref().map(|m| m.session.clone())).filter(|id| Some(id.as_str()) != not)).await
}

fn events_of(dir: &Path) -> Vec<EventKind> {
    store::read::iter(dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(ev) => Some(ev),
            _ => None,
        })
        .collect()
}

/// The readiness levels that the session in `dir` wrote.
fn levels_of(dir: &Path) -> Vec<StartReadiness> {
    events_of(dir)
        .into_iter()
        .filter_map(|e| match e {
            EventKind::Readiness { level } => Some(level),
            _ => None,
        })
        .collect()
}

/// f8: the start check ended before the session opened (the feed holds NO-GO before `run`). The
/// session writes the level right after `Start`, and the live mark is "not healthy", not unknown.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_level_in_the_feed_before_the_run_is_written_right_after_start() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let (_level, feed) = watch::channel(Some(StartReadiness::NoGo));
    let live = Live::new();
    let opts = RunOpts { readiness: Some(feed), ..RunOpts::default() };
    let (ctl, ctl_rx) = control::channel();
    let (stop, stop_rx) = mpsc::channel(1);
    let run = tokio::spawn(run_with(lo_config(d.path()), opts, live.clone(), (ctl, ctl_rx), stop_rx, None));
    let id = session_after(&live, None).await;
    let want = Some(DailyCanary { healthy: false, reason: Some("readiness_no_go".into()) });
    poll_for(&format!("the live mark stays {:?}", live.read(|s| s.canary.clone())), || {
        (live.read(|s| s.canary.clone()) == want).then_some(())
    })
    .await;
    stop.send("test").await.unwrap();
    run.await.unwrap().unwrap();
    let events = events_of(&d.path().join(&id));
    let start = events.iter().position(|e| matches!(e, EventKind::Start { .. })).expect("a start event");
    let next = events.get(start + 1);
    assert!(matches!(next, Some(EventKind::Readiness { level: StartReadiness::NoGo })), "after start: {next:?}");
    assert_eq!(levels_of(&d.path().join(&id)), [StartReadiness::NoGo], "written once");
}

/// The observation queue of the target watch of session `id`.
async fn watch_of(p: &Process, id: &str) -> mpsc::Sender<target_watch::Observation> {
    let now = || p.live.read(|s| s.session.as_ref().map(|m| m.session.clone()));
    poll_for(&format!("no target watch in session {id}"), || if now().as_deref() == Some(id) { p.watch_tap.get() } else { None }).await
}

/// The first read fills the empty gateway fields of `lo`; two reads of another router confirm the
/// change (as `tests::send_split`). A session that already ended has closed its queue.
async fn send_split(tx: &mpsc::Sender<target_watch::Observation>) {
    for mac in ["02:00:00:00:00:01", "02:00:00:00:00:02", "02:00:00:00:00:02"] {
        let read = PathTarget {
            iface: "lo".into(),
            role: IfaceRole::Ethernet,
            gateway_ip: "192.0.2.1".parse().ok(),
            gateway_mac: Some(mac.into()),
            subnet: Some("192.0.2.0/24".into()),
            ssid: None,
        };
        if tx.send(read).await.is_err() {
            return;
        }
    }
}

/// A start check of the binary as the run sees it.
struct FakeCheck {
    /// The level of each finished run.
    feed: ReadinessFeed,
    check: NewCheck,
    /// Each start sends its answer slot here; the test gives the level.
    asked: mpsc::UnboundedReceiver<oneshot::Sender<StartReadiness>>,
    /// Each run sends what it gave when it ends.
    ended: mpsc::UnboundedReceiver<Option<StartReadiness>>,
}

/// A [`FakeCheck`] whose feed holds `first`. The level of a run also goes into the feed, as the
/// runner does it.
fn fake_check(first: StartReadiness) -> FakeCheck {
    let (level, feed) = watch::channel(Some(first));
    let (ask, asked) = mpsc::unbounded_channel();
    let (end, ended) = mpsc::unbounded_channel();
    let level = Arc::new(level);
    let check = NewCheck::new(move || {
        let (answer, got) = oneshot::channel();
        let _ = ask.send(answer);
        let (level, end) = (level.clone(), end.clone());
        Box::pin(async move {
            let got = got.await.ok();
            if got.is_some() {
                level.send_replace(got); // a run that timed out writes no level
            }
            let _ = end.send(got);
            got
        })
    });
    FakeCheck { feed, check, asked, ended }
}

/// f2 (0461 r1 f2) and its hard cases. Row 1: GO on network 1, a move to network 2 -> no GO in
/// the new session before its own check ends. Row 2: NO-GO at start (no Wi-Fi), the path comes
/// up on a new network -> the own check gives GO, the session records it. Then a switch with no
/// network change carries the newest level, as before, and starts no check.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_network_change_opens_a_session_that_waits_for_its_own_check() {
    let _desk = crate::desk_lock::own_desk().await;
    use StartReadiness::{Go, NoGo};
    for (case, before, own) in [("GO on network 1", Go, NoGo), ("NO-GO at start", NoGo, Go)] {
        let d = tempfile::tempdir().unwrap();
        let cfg = Arc::new(lo_config(d.path()));
        let FakeCheck { feed, check, mut asked, .. } = fake_check(before);
        let mut p = Process::new(cfg.clone(), resolve_ifaces(&cfg), Live::new());
        (p.readiness, p.new_check) = (Some(feed), Some(check));
        let p = Arc::new(p);
        let (ctl, mut ctl_rx) = control::channel();
        let (stop, mut stop_rx) = mpsc::channel(1);
        let pp = p.clone();
        let run = tokio::spawn(async move { session_loop(&pp, SessionRequest::default(), false, &mut stop_rx, &mut ctl_rx).await });
        let first = session_after(&p.live, None).await;
        send_split(&watch_of(&p, &first).await).await;
        let second = session_after(&p.live, Some(&first)).await;
        let answer = tokio::time::timeout(PATIENCE, asked.recv()).await.expect("the new session starts a check").unwrap();
        assert_eq!(p.live.read(|s| s.readiness), None, "{case}: unknown before the own check ends");
        answer.send(own).unwrap();
        poll_for(&format!("{case}: the own level is not live"), || (p.live.read(|s| s.readiness) == Some(own)).then_some(())).await;
        let desk = SessionRequest { point: Some("Desk".into()), ..Default::default() };
        let third = ctl.start_session(desk).await.expect("the switch is answered");
        poll_for(&format!("{case}: the switch carries no level"), || (p.live.read(|s| s.readiness) == Some(own)).then_some(())).await;
        stop.send("test").await.unwrap();
        run.await.unwrap().unwrap();
        let levels = |id: &str| levels_of(&d.path().join(id));
        assert_eq!((levels(&first), levels(&second), levels(&third)), (vec![before], vec![own], vec![own]), "{case}");
        assert!(asked.try_recv().is_err(), "{case}: a switch starts no check");
    }
}

/// f1 (r1): a session switch after a network change, before a check of the new network gave a
/// level. Row 1: the switch comes before the own check ends. Row 2: the own check timed out, then
/// a switch. The switched session writes no GO of the network before (no "Canary healthy"); it
/// starts a check of its own and records that level.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_switch_after_a_network_change_carries_no_level_of_the_network_before() {
    let _desk = crate::desk_lock::own_desk().await;
    use StartReadiness::{Go, NoGo};
    for case in ["switch before the own check ends", "own check timed out, then a switch"] {
        let d = tempfile::tempdir().unwrap();
        let cfg = Arc::new(lo_config(d.path()));
        let FakeCheck { feed, check, mut asked, mut ended } = fake_check(Go);
        let mut p = Process::new(cfg.clone(), resolve_ifaces(&cfg), Live::new());
        (p.readiness, p.new_check) = (Some(feed), Some(check));
        let p = Arc::new(p);
        let (ctl, mut ctl_rx) = control::channel();
        let (stop, mut stop_rx) = mpsc::channel(1);
        let pp = p.clone();
        let run = tokio::spawn(async move { session_loop(&pp, SessionRequest::default(), false, &mut stop_rx, &mut ctl_rx).await });
        let first = session_after(&p.live, None).await;
        send_split(&watch_of(&p, &first).await).await;
        let second = session_after(&p.live, Some(&first)).await;
        let own = tokio::time::timeout(PATIENCE, asked.recv()).await.expect("the new session starts a check").unwrap();
        if case.starts_with("own check timed out") {
            drop(own); // the own check ends with no level
            let end = tokio::time::timeout(PATIENCE, ended.recv()).await.expect("the own check ends");
            assert_eq!(end, Some(None), "{case}: the own check gave no level");
        }
        let before = watch_of(&p, &second).await;
        let desk = SessionRequest { point: Some("Desk".into()), ..Default::default() };
        let third = ctl.start_session(desk).await.expect("the switch is answered");
        // The target watch of the third session starts after its open (and its readiness write).
        poll_for("no target watch in the third session", || p.watch_tap.get().filter(|tx| !tx.same_channel(&before))).await;
        assert_eq!(p.live.read(|s| s.readiness), None, "{case}: the switch writes no level of the network before");
        let answer = tokio::time::timeout(PATIENCE, asked.recv()).await.expect("the switched session starts a check").unwrap();
        answer.send(NoGo).unwrap();
        poll_for(&format!("{case}: the own level is not live"), || (p.live.read(|s| s.readiness) == Some(NoGo)).then_some(())).await;
        stop.send("test").await.unwrap();
        run.await.unwrap().unwrap();
        let levels = |id: &str| levels_of(&d.path().join(id));
        assert_eq!((levels(&first), levels(&second), levels(&third)), (vec![Go], vec![], vec![NoGo]), "{case}");
    }
}

/// Task 0437 item 9 (0422 r1 f2): with `intervals.host_s = 0` the run writes no counters line; with
/// a host period it writes one at the start of the session (the first read comes at once).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn host_s_zero_starts_no_counters_task() {
    let _desk = crate::desk_lock::own_desk().await;
    const WINDOW: Duration = Duration::from_secs(4);
    for (host_s, want) in [(30, true), (0, false)] {
        let d = tempfile::tempdir().unwrap();
        let mut cfg = lo_config(d.path());
        cfg.intervals.host_s = host_s;
        let live = Live::new();
        let mut feed = live.feed.subscribe();
        let (ctl, ctl_rx) = control::channel();
        let (stop, stop_rx) = mpsc::channel(1);
        let run = tokio::spawn(run_with(cfg, RunOpts::default(), live.clone(), (ctl, ctl_rx), stop_rx, None));
        let counters = async {
            loop {
                match feed.recv().await {
                    Ok(env) if matches!(env.rec, Record::Counters(_)) => return,
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => std::future::pending().await,
                }
            }
        };
        let got = tokio::time::timeout(WINDOW, counters).await.is_ok();
        stop.send("test").await.unwrap();
        run.await.unwrap().unwrap();
        assert_eq!(got, want, "host_s = {host_s}");
    }
}
