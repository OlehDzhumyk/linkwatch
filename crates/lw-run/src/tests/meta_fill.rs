//! A fill during a run reaches `meta.json` (task 0446). Placeholders only.

use super::*;
use serde_json::Value;
use std::time::SystemTime;

const MAC_A: &str = "02:00:00:00:00:01";
const MAC_B: &str = "02:00:00:00:00:02";

fn read_meta(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// `meta` without the two lists that the run writes after the start.
fn without_fills(mut meta: Value) -> Value {
    meta.as_object_mut().unwrap().remove("targets");
    meta.as_object_mut().unwrap().remove("adapters");
    meta
}

/// The adapter of `lo` in the `meta.json` at `path`, when the run wrote it (task 0662).
async fn adapter_of_lo(path: &Path) -> Value {
    let entry = || read_meta(path).map(|m| m["adapters"][0].clone()).filter(|a| a["iface"] == "lo");
    poll_for("the adapter of lo never reached meta.json", entry).await
}

/// Which file is at `path`: an atomic write puts another one there.
fn file_id(path: &Path) -> (u64, SystemTime) {
    let m = std::fs::metadata(path).unwrap();
    (inode_of(&m), m.modified().unwrap())
}

#[cfg(unix)]
fn inode_of(m: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::ino(m)
}

/// Another system: no inode; the change time shows the write.
#[cfg(not(unix))]
fn inode_of(_m: &std::fs::Metadata) -> u64 {
    0
}

/// A run that fills the gateway MAC writes it to `meta.json` once and keeps the other fields. A
/// restart on a new router (same gateway IP and subnet, new MAC) then opens a new session.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_filled_gateway_mac_reaches_meta_json_and_splits_the_next_start() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let m = start_monitor(d.path(), SessionRequest::default());
    let first = wait_session(&m.p.live, None).await;
    let tx = watch_of(&m.p, &first.session).await;
    let path = d.path().join(&first.session).join("meta.json");
    let before = read_meta(&path).expect("meta.json of the open session");
    tx.send(gateway_read(MAC_A)).await.unwrap();
    let after =
        poll_for("the filled gateway MAC never reached meta.json", || read_meta(&path).filter(|v| v["targets"][0]["gateway_mac"] == MAC_A))
            .await;
    assert_eq!(without_fills(after), without_fills(before));
    adapter_of_lo(&path).await; // it writes the file too

    let written = file_id(&path);
    for _ in 0..2 {
        tx.send(gateway_read(MAC_A)).await.unwrap();
    }
    m.stop.send("test").await.unwrap();
    m.run.await.unwrap().unwrap();
    assert_eq!(file_id(&path), written, "meta.json was written again with no new field");

    let next = choose_session(d.path(), &SessionRequest::default(), false, &m.p.config_json, &[gateway_read(MAC_B)]);
    assert_ne!(next.id, first.session, "{next:?}");
    assert!(next.network_note.as_deref().is_some_and(|n| n.contains("gateway MAC")), "{next:?}");
}

/// A session of an older version (no `targets`) continues and gets them: this also covers a fill
/// that a crash lost. Every other field stays, also one that this version does not know.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_continued_session_gets_its_targets_and_keeps_every_other_field() {
    let _desk = crate::desk_lock::own_desk().await;
    const OLD: &str = "20261208T010203Z";
    let d = tempfile::tempdir().unwrap();
    let old = serde_json::json!({
        "v": SCHEMA_VERSION,
        "session": OLD,
        "started": "2026-12-08T01:02:03Z",
        "host": "h",
        "version": "0.13.0",
        "config": config_json(&test_config(d.path())),
        "from_a_newer_version": {"kept": true},
    });
    std::fs::create_dir(d.path().join(OLD)).unwrap();
    let path = d.path().join(OLD).join("meta.json");
    std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();

    let m = start_monitor(d.path(), SessionRequest::default());
    assert_eq!(wait_session(&m.p.live, None).await.session, OLD);
    let new = poll_for("no targets in the continued meta.json", || read_meta(&path).filter(|v| v["targets"][0]["iface"] == "lo")).await;
    let adapter = adapter_of_lo(&path).await;
    m.stop.send("test").await.unwrap();
    m.run.await.unwrap().unwrap();
    assert_eq!(adapter["bus"], "virtual", "{adapter}");
    assert_eq!(without_fills(new), old);
}

/// Task 0497 f3 (arch review B): `meta.json` kept `[web] token`, `alerts.bearer_token`, the ntfy
/// topic and `router.nvd_api_key` in clear text, and a session folder sent for a bug report sent
/// them. A run with each secret planted writes a `meta.json` that holds none of them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn meta_json_holds_no_secret_of_the_config() {
    let _desk = crate::desk_lock::own_desk().await;
    const SECRETS: [&str; 4] = ["PLANTED_WEB", "PLANTED_BEARER", "https://ntfy.invalid/PLANTED_TOPIC", "PLANTED_NVD"];
    let d = tempfile::tempdir().unwrap();
    let mut cfg = test_config(d.path());
    cfg.web.token = Some(SECRETS[0].into());
    cfg.alerts.bearer_token = Some(SECRETS[1].into());
    cfg.alerts.webhook_url = Some(SECRETS[2].into());
    cfg.router.nvd_api_key = Some(SECRETS[3].into());
    let cfg = Arc::new(cfg);
    let p = Arc::new(Process::new(cfg.clone(), resolve_ifaces(&cfg), Live::new()));
    let (_ctl, mut ctl_rx) = control::channel();
    let (stop, mut stop_rx) = mpsc::channel(1);
    let pp = p.clone();
    let run = tokio::spawn(async move { session_loop(&pp, SessionRequest::default(), false, &mut stop_rx, &mut ctl_rx).await });
    let session = wait_session(&p.live, None).await.session;
    stop.send("test").await.unwrap();
    run.await.unwrap().unwrap();

    let meta = std::fs::read_to_string(d.path().join(&session).join("meta.json")).unwrap();
    for secret in SECRETS {
        assert!(!meta.contains(secret), "meta.json holds a secret of the config");
    }
    assert_eq!(read_meta(&d.path().join(&session).join("meta.json")).unwrap()["config"]["web"]["token"], "<hidden>");

    // Hard case: a config with no secrets is stored as it is.
    let plain = test_config(d.path());
    assert_eq!(config_json(&plain), serde_json::to_value(&plain).unwrap());
}
