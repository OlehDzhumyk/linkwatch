//! Task 0556: no journal line at INFO or above holds a MAC or the data dir. An interface name made
//! from a MAC (`wlx<12 hex digits>`) is its alias in the interface field and in an error text; any
//! other name stays. The MACs are of the documentation range (RFC 7042), the names are invented.

use super::Repeats;
use super::capture::{Lines, capture};
use crate::config::{Config, IfaceConfig};
use crate::fs_network_facts::ctx_on;
use crate::model::{
    EventKind, HostAlertKind, IfaceRole, PathState, PathTarget, PmtuRole, PmtuTrigger, Record, SpeedResult, Stream, TraceTrigger,
};
use crate::tick::trace_trigger::{TraceJob, TraceRequest};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::instrument::WithSubscriber;

const WLX: &str = "wlx00005e005301";
const ENX: &str = "enx00005e005302";
/// The interface name and what a line shows for it.
const NAMES: [(&str, &str); 3] = [(WLX, "wifi-usb"), (ENX, "eth-usb"), ("wlo1", "wlo1")];
/// The part of both MACs that no line may hold.
const MAC_PART: &str = "5e0053";

/// Each of `words` is in a visible line, and every visible line has `shown` and no MAC.
fn assert_shown(lines: &Lines, words: &[&str], shown: &str) {
    let visible = lines.visible();
    for w in words {
        assert!(visible.iter().any(|l| l.contains(w)), "no line {w:?}: {visible:?}");
    }
    for l in &visible {
        assert!(l.contains(shown) && !l.contains(MAC_PART), "want {shown}: {l}");
    }
}

#[test]
fn the_event_lines_have_the_alias() {
    for (name, shown) in NAMES {
        let (lines, _g) = capture();
        let state = |from, to| EventKind::StateChange { iface: name.into(), from, to, prev_duration_s: 5.0 };
        super::event_line(&state(PathState::Ok, PathState::WanDown));
        super::event_line(&state(PathState::WanDown, PathState::Ok));
        super::event_line(&EventKind::host_alert(HostAlertKind::DriverReset, format!("{name}: interface gone"), Some(name)));
        assert_shown(&lines, &["path down", "path state changed", "host alert"], shown);
    }
}

/// The error of a Wi-Fi read names the interface in its text.
#[test]
fn a_failed_read_has_the_alias_also_in_the_error_text() {
    for (name, shown) in NAMES {
        let (lines, _g) = capture();
        let err = anyhow::anyhow!("interface {name} not found").context("GET_STATION");
        let mut repeats = Repeats::default();
        for _ in 0..super::limits::REPEAT_COUNT_EVERY {
            repeats.failed("station read", name, &err);
        }
        repeats.ok("station read", name);
        crate::wifi_tasks::log_scan_denied(name, &err);
        crate::wifi_tasks::log_scan_failed(name, &err);
        let words = ["station read failed", "still fails", "works again", "cannot trigger scan", "scan results failed"];
        assert_shown(&lines, &words, shown);
        let texts = lines.visible().iter().filter(|l| l.contains(&format!("GET_STATION: interface {shown} not found"))).count();
        assert_eq!(texts, 4, "the error text stays: {:?}", lines.visible());
    }
}

fn target(iface: &str, gateway_mac: &str) -> PathTarget {
    PathTarget {
        iface: iface.into(),
        role: IfaceRole::Ethernet,
        gateway_ip: "192.0.2.1".parse().ok(),
        gateway_mac: Some(gateway_mac.into()),
        subnet: Some("192.0.2.0/24".into()),
        ssid: None,
    }
}

/// The first read is of the start network; two reads of another router confirm the change.
const SPLIT: [&str; 3] = ["02:00:00:00:00:01", "02:00:00:00:00:02", "02:00:00:00:00:02"];

#[tokio::test]
async fn the_task_lines_have_the_alias() {
    for (name, shown) in NAMES {
        let (d, sys) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (ctx, _stop) = ctx_on(d.path(), &["lo"], Config::default()).await;
        let (lines, _g) = capture();
        crate::background::log_speed(&SpeedResult { iface: name.into(), ..Default::default() });
        crate::observer::record_lan(&ctx, name, 24, Default::default());

        std::fs::create_dir_all(sys.path().join(name).join("device")).unwrap();
        std::fs::write(sys.path().join(name).join("type"), "1\n").unwrap();
        crate::hot_add::rescan(sys.path(), &crate::hot_add::IfaceList::default(), &mut |_| {});

        let parts = crate::target_watch::task::watch_parts(vec![target(name, SPLIT[0])], Default::default(), &Default::default());
        for mac in SPLIT {
            parts.view.observe(target(name, mac));
        }
        parts.task.lock().await.take_queued(&ctx);
        assert_shown(&lines, &["speed test", "LAN device sweep", "a new interface appeared", "joined another network"], shown);
    }
}

/// The level is not `deep`, so the trace ends before its first packet.
#[tokio::test]
async fn the_trace_lines_have_the_alias() {
    use crate::trace_task::{TraceQueue, log_pmtu, run_one};
    for (name, shown) in NAMES {
        let (d, no_target) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (ctx, _s1) = ctx_on(d.path(), &["lo"], Config::default()).await;
        let mut cfg = Config::default();
        cfg.targets.internet = Vec::new();
        let (without, _s2) = ctx_on(no_target.path(), &["lo"], cfg).await;
        let req =
            || TraceRequest { iface: name.into(), job: TraceJob::Trace { trigger: TraceTrigger::Baseline, onset: None, state: None } };
        let (lines, _g) = capture();
        let (tx, _rx) = mpsc::channel(1);
        let mut queue = TraceQueue::new(tx);
        assert_eq!([queue.offer(req()), queue.offer(req())], [true, false]);
        run_one(ctx, req()).await;
        run_one(without, req()).await;
        let out = lw_sense::probe::pmtu::PmtuOutcome { sizes: Vec::new(), error: Some("no_device") };
        log_pmtu(name, PmtuTrigger::DeepStart, PmtuRole::Gateway, &out);
        assert_shown(&lines, &["trace queue full", "path trace skipped", "path trace", "path mtu probe"], shown);
    }
}

fn config(data_dir: &Path, iface: &str) -> Config {
    let mut cfg = Config {
        data_dir: data_dir.to_path_buf(),
        interfaces: vec![IfaceConfig { name: iface.into(), role: Some(IfaceRole::Ethernet) }],
        ..Default::default()
    };
    cfg.targets.isp_hop_auto = false;
    cfg.speed.enabled = false;
    cfg.router.enabled = false;
    cfg.intervals.host_s = 0;
    cfg
}

/// The lines of `lines` that hold `word`, when there is at least one.
fn with(lines: &Lines, word: &str) -> Vec<String> {
    let found: Vec<_> = lines.visible().into_iter().filter(|l| l.contains(word)).collect();
    assert!(!found.is_empty(), "no line {word:?}: {:?}", lines.visible());
    found
}

/// A start error goes to stderr, and under systemd to the journal. It has no data dir, and says
/// where a person finds it. Rows: the data dir cannot be made; another instance holds it.
#[tokio::test]
async fn a_start_error_has_no_data_dir_and_the_interface_line_has_the_alias() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("lw-anna"), "a file").unwrap();
    let held = d.path().join("lw-held");
    let (_holder, _stop) = ctx_on(&held, &["lo"], Config::default()).await;
    for (data, want) in [(d.path().join("lw-anna/data"), "cannot create data dir <dir>: "), (held, "data dir <dir> is in use by another")] {
        let (lines, _g) = capture();
        let (_stop_tx, stop_rx) = mpsc::channel(1);
        let control = crate::control::channel();
        let run = crate::run_with(config(&data, WLX), Default::default(), crate::Live::new(), control, stop_rx, None);
        let e = format!("{:#}", run.await.unwrap_err());
        assert!(e.starts_with(want) && e.contains("`data_dir` in the config or --data-dir"), "{e}");
        let root = d.path().display().to_string();
        assert!(!e.contains(&root) && !e.contains("lw-anna") && !e.contains("lw-held"), "{e}");
        lines.visible().iter().for_each(|l| assert!(!l.contains(&root), "{l}"));
        for l in with(&lines, "monitoring interfaces") {
            assert!(l.contains("wifi-usb") && !l.contains(MAC_PART), "{l}");
        }
    }
}

/// Looks every 50 ms until `f` gives a value; the limit is for a test that fails.
async fn until<T>(mut f: impl FnMut() -> Option<T>) -> T {
    let mut every = tokio::time::interval(Duration::from_millis(50));
    let found = async {
        loop {
            every.tick().await;
            if let Some(v) = f() {
                return v;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(20), found).await.expect("it did not happen")
}

/// The notes in the events of every session below `data_dir`.
fn stored_notes(data_dir: &Path) -> Vec<String> {
    let sessions = crate::store::read::sessions(data_dir);
    let events = sessions.iter().flat_map(|(dir, _)| crate::store::read::iter(dir, Stream::Events));
    events.filter_map(|e| if let Record::Event(EventKind::Note { text }) = e.rec { Some(text) } else { None }).collect()
}

/// The run opens a new session after a network change. Task 0560: the note of that session has the
/// alias in its journal line only; the stored note keeps the name.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_line_of_a_network_change_has_the_alias() {
    let _desk = crate::desk_lock::own_desk().await;
    const NEW: &str = "joined another network: opening a new session";
    const NOTE: &str = "network differs from session";
    let d = tempfile::tempdir().unwrap();
    let cfg = Arc::new(config(d.path(), ENX));
    let p = Arc::new(crate::Process::new(cfg, vec![(ENX.into(), IfaceRole::Ethernet)], crate::Live::new()));
    let (_ctl, mut ctl_rx) = crate::control::channel();
    let (stop, mut stop_rx) = mpsc::channel(1);
    let (lines, _g) = capture();
    let pp = p.clone();
    let looped = async move { crate::session_loop(&pp, Default::default(), false, &mut stop_rx, &mut ctl_rx).await };
    let run = tokio::spawn(looped.with_subscriber(lines.clone()));
    let tx = until(|| p.watch_tap.get()).await;
    for mac in SPLIT {
        let _ = tx.send(target(ENX, mac)).await;
    }
    until(|| [NEW, NOTE].iter().all(|w| lines.visible().iter().any(|l| l.contains(w))).then_some(())).await;
    stop.send("test").await.unwrap();
    run.await.unwrap().unwrap();
    for l in with(&lines, NEW).into_iter().chain(with(&lines, NOTE)) {
        assert!(l.contains("eth-usb") && !l.contains(MAC_PART), "{l}");
    }
    let notes = stored_notes(d.path());
    assert!(notes.iter().any(|n| n.starts_with(NOTE) && n.contains(&format!("path {ENX}, "))), "{notes:?}");
}
