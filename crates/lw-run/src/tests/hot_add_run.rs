//! Task 0434 through the whole run: auto mode with no interface at start, and the hot add.

use super::*;

/// Auto mode: the config lists no interface.
fn auto_config(data_dir: &Path) -> Config {
    let mut cfg = test_config(data_dir);
    cfg.interfaces.clear();
    cfg
}

fn events(dir: &Path) -> Vec<EventKind> {
    store::read::iter(dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(ev) => Some(ev),
            _ => None,
        })
        .collect()
}

/// Reject (a) on the test host: in auto mode the run opens a session and keeps going, also when
/// the host has no physical interface (before: it stopped at once, and `Restart=always` looped).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auto_mode_keeps_running_with_no_interface() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let cfg = auto_config(d.path());
    // Task 0627: a system whose interfaces cannot be read has its own note.
    let want = match find_ifaces(&cfg) {
        Some(found) => found.paths.is_empty().then_some(hot_add::WAITING),
        None => Some(hot_add::LIST_UNREAD),
    };
    let live = Live::new();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let mut run = tokio::spawn(run_with(cfg, RunOpts::default(), live.clone(), (ctl, ctl_rx), stop_rx, None));
    let s = wait_session(&live, None).await;
    assert!(tokio::time::timeout(Duration::from_millis(1500), &mut run).await.is_err(), "the run stopped");
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();
    let evs = events(&d.path().join(&s.session));
    assert!(!evs.iter().any(|e| matches!(e, EventKind::TaskRestart { .. })), "{evs:?}");
    let notes = |of: &str| evs.iter().any(|e| matches!(e, EventKind::Note { text } if text == of));
    for note in [hot_add::WAITING, hot_add::LIST_UNREAD] {
        assert_eq!(notes(note), want == Some(note), "{note}: {evs:?}");
    }
}

/// A run on the fake sysfs `sys` (rescan every 100 ms). Returns the run and its stop sender.
fn run_on_fake(cfg: Config, live: &Live, sys: &Path) -> (tokio::task::JoinHandle<anyhow::Result<()>>, mpsc::Sender<&'static str>) {
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let fake = hot_add::SysNet { root: sys.to_path_buf(), rescan: Duration::from_millis(100) };
    (tokio::spawn(run_on(cfg, RunOpts::default(), live.clone(), (ctl, ctl_rx), stop_rx, None, fake)), stop_tx)
}

/// A physical interface under the fake sysfs `root`, with a name that the test host does not have.
fn plug(root: &Path, name: &str) {
    std::fs::create_dir_all(root.join(name).join("device")).unwrap();
    std::fs::write(root.join(name).join("type"), "1\n").unwrap();
}

/// Ticks of the path `iface` in the live snapshot; None: no live row.
fn ticks(live: &Live, iface: &str) -> Option<u64> {
    live.read(|s| s.ifaces.get(iface).map(|i| i.ticks))
}

/// Reject (a): zero interfaces at start; the run keeps going, notes that it waits, and an
/// interface that appears later is probed in the same session (one stop, no restart), with one
/// `link_change` and no `task_restart`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_interface_that_appears_later_is_probed_without_a_restart() {
    let _desk = crate::desk_lock::own_desk().await;
    let (d, sys) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let live = Live::new();
    let (mut run, stop) = run_on_fake(auto_config(d.path()), &live, sys.path());
    let s = wait_session(&live, None).await;
    assert!(tokio::time::timeout(Duration::from_millis(1000), &mut run).await.is_err(), "the run stopped with no interface");
    plug(sys.path(), "eth97");
    poll_for("eth97 is not probed", || ticks(&live, "eth97").filter(|t| *t > 0)).await;
    assert!(!run.is_finished());
    stop.send("test").await.unwrap();
    run.await.unwrap().unwrap();

    let dir = d.path().join(&s.session);
    assert_eq!(stop_reasons(&dir), ["test"], "one session, no restart");
    let evs = events(&dir);
    assert!(!evs.iter().any(|e| matches!(e, EventKind::TaskRestart { .. })), "{evs:?}");
    let waits = evs.iter().filter(|e| matches!(e, EventKind::Note { text } if text == hot_add::WAITING)).count();
    assert_eq!(waits, 1, "{evs:?}");
    let changes = evs.iter().filter(|e| matches!(e, EventKind::LinkChange { iface, .. } if iface == "eth97")).count();
    assert_eq!(changes, 1, "{evs:?}");
    let samples = store::read::iter(&dir, Stream::Samples).filter(|e| matches!(&e.rec, Record::Sample(s) if s.iface == "eth97")).count();
    assert!(samples > 0, "no stored sample of eth97");
}

/// Reject (c): with `[[interfaces]]` the list is the config: a new interface is not added.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn explicit_mode_adds_no_interface() {
    let _desk = crate::desk_lock::own_desk().await;
    let (d, sys) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let live = Live::new();
    let (run, stop) = run_on_fake(test_config(d.path()), &live, sys.path());
    wait_session(&live, None).await;
    plug(sys.path(), "eth97");
    // Control: the configured path has two more ticks (2 s, 20 rescan periods) meanwhile.
    let from = ticks(&live, "lo").unwrap_or(0);
    poll_for("lo is not probed", || ticks(&live, "lo").filter(|t| *t >= from + 2)).await;
    assert_eq!(ticks(&live, "eth97"), None, "a new interface was added in explicit mode");
    stop.send("test").await.unwrap();
    run.await.unwrap().unwrap();
}
