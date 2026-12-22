//! docs/FAILURE-SCENARIOS.md E5: the package is upgraded during a session. The service restarts
//! with the settings of the new package. The same session goes on, and a note names what changed.

use super::*;

/// The events of a session directory.
fn events_of(dir: &Path) -> Vec<EventKind> {
    store::read::iter(dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(ev) => Some(ev),
            _ => None,
        })
        .collect()
}

/// Runs the monitor until its heartbeat reached the store, then stops it as a signal does.
async fn run_until_heartbeat(cfg: Config) -> String {
    run_and_look(cfg, async |_| ()).await.0
}

/// As [`run_until_heartbeat`]; `look` runs after the heartbeat, before the stop.
async fn run_and_look<T>(cfg: Config, look: impl AsyncFnOnce(&mut broadcast::Receiver<Arc<Envelope>>) -> T) -> (String, T) {
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let run = tokio::spawn(run_with(cfg, RunOpts::default(), live.clone(), (ctl, ctl_rx), stop_rx, None));
    let session = wait_session(&live, None).await.session;
    let beat = async { while !matches!(feed.recv().await.expect("the monitor stopped").rec, Record::Heartbeat { .. }) {} };
    tokio::time::timeout(Duration::from_secs(20), beat).await.expect("no heartbeat");
    let seen = look(&mut feed).await;
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();
    (session, seen)
}

/// Task 0638: `level` and `check` find the session of the service also after a restart that
/// continues it, and not after a clean stop, although the heartbeat is some seconds old then.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fs_e05_c_the_session_runs_after_a_restart_and_not_after_a_stop() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let cfg = test_config(d.path());
    let running = || crate::level_task::live_session_dir(d.path(), chrono::Utc::now(), cfg.intervals.heartbeat_s);
    let summary = || d.path().read_dir().unwrap().flatten().find_map(|e| store::read::summary(&e.path()));
    let look = async |feed: &mut broadcast::Receiver<Arc<Envelope>>| {
        // The store tells the feed of a record before it flushes the batch. One tick (1 s) lies
        // between two samples, so the batch of the heartbeat is on the disk at the second one.
        next_sample(feed).await;
        next_sample(feed).await;
        (running(), summary())
    };
    let (first, seen) = run_and_look(cfg.clone(), look).await;
    let dir = d.path().join(&first);
    assert_eq!((seen.0, running()), (Some(dir.clone()), None), "run 1: (running, stopped)");
    let of_run_1 = summary();
    assert!(seen.1.is_none() && of_run_1.is_some(), "the stop of run 1 writes the summary");
    let (second, seen) = run_and_look(cfg.clone(), look).await;
    assert_eq!(second, first, "the restart continues the session");
    assert_eq!(seen.0, Some(dir), "run 2 records");
    assert_eq!(seen.1, of_run_1, "the web session list keeps the numbers of run 1 while run 2 records");
    assert_eq!(running(), None, "run 2 stopped");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fs_e05_a_restart_with_the_settings_of_a_new_package_continues_the_session() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let mut old = test_config(d.path());
    old.speed.interval_min = 60;
    let first = run_until_heartbeat(old.clone()).await;

    // The new package: another speed test interval (the setting that is not a measurement
    // setting). The old session is closed, as `systemctl restart` stops it with a signal.
    let mut new = old.clone();
    new.speed.interval_min = 360;
    let second = run_until_heartbeat(new).await;
    assert_eq!(second, first, "the session must go on after the upgrade");

    let dir = d.path().join(&first);
    assert_eq!(stop_reasons(&dir), ["test", "test"], "two runs, one session");
    let evs = events_of(&dir);
    let starts = evs.iter().filter(|e| matches!(e, EventKind::Start { .. })).count();
    assert_eq!(starts, 2, "{evs:?}");
    let notes: Vec<&str> = evs.iter().filter_map(|e| if let EventKind::Note { text } = e { Some(text.as_str()) } else { None }).collect();
    assert_eq!(notes, ["config changed: speed"], "the note names what the upgrade changed");

    // A measurement setting changed by the upgrade is another measurement: a new session.
    let mut other = old;
    other.targets.internet = vec![Ipv4Addr::new(192, 0, 2, 9).into()];
    assert_ne!(run_until_heartbeat(other).await, first);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fs_e05_b_a_session_stored_before_ipv6_probing_does_not_continue_under_it() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let cfg = test_config(d.path());
    let first = run_until_heartbeat(cfg.clone()).await;

    // A package before task 0462 sent no IPv6 probe and did not know `targets.ipv6`,
    // `targets.internet6` and `targets.tcp6`: its meta.json has none of them. The samples of the
    // new package with `ipv6 = "auto"` measure more, so they start a new session (task 0462
    // reject 2).
    let meta_path = d.path().join(&first).join(store::META_FILE);
    let mut meta: serde_json::Value = serde_json::from_slice(&std::fs::read(&meta_path).unwrap()).unwrap();
    let targets = meta["config"]["targets"].as_object_mut().unwrap();
    for key in ["ipv6", "internet6", "tcp6"] {
        assert!(targets.remove(key).is_some(), "the new package writes targets.{key}");
    }
    std::fs::write(&meta_path, serde_json::to_vec(&meta).unwrap()).unwrap();

    let second = run_until_heartbeat(cfg).await;
    assert_ne!(second, first, "IPv6 probing is another measurement");
    assert_eq!(stop_reasons(&d.path().join(&first)), ["test"], "the old session got no second run");
}
