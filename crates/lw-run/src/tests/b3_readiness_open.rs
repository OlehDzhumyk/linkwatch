//! Task 0481 f8 and f2: the readiness that a session writes when it opens. A session that a start
//! or a switch opens writes the newest level of the process next to `Start`; a session that a
//! network change opens writes none and waits for a check of its own.

use super::*;
use crate::model::Stream;
use crate::model::daily_summary::DailyCanary;
use std::path::Path;

/// Longest wait for a thing that takes a few seconds at most.
const PATIENCE: Duration = Duration::from_secs(15);

/// A monitor on `lo` with no slow task (as `tests::test_config`).
fn lo_config(data_dir: &Path) -> Config {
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
async fn poll_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let found = async {
        loop {
            if let Some(v) = f() {
                return v;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(PATIENCE, found).await.unwrap_or_else(|_| panic!("{what}"))
}

/// The session of `live` once it is not `not`.
async fn session_after(live: &Live, not: Option<&str>) -> String {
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
