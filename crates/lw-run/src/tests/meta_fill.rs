//! A fill during a run reaches `meta.json` (task 0446). Placeholders only.

use super::*;
use serde_json::Value;
use std::os::unix::fs::MetadataExt;

const MAC_A: &str = "02:00:00:00:00:01";
const MAC_B: &str = "02:00:00:00:00:02";

fn read_meta(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn without_targets(mut meta: Value) -> Value {
    meta.as_object_mut().unwrap().remove("targets");
    meta
}

/// Which file is at `path`: an atomic write puts another one there.
fn file_id(path: &Path) -> (u64, i64, i64) {
    let m = std::fs::metadata(path).unwrap();
    (m.ino(), m.mtime(), m.mtime_nsec())
}

/// A run that fills the gateway MAC writes it to `meta.json` once and keeps the other fields. A
/// restart on a new router (same gateway IP and subnet, new MAC) then opens a new session.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_filled_gateway_mac_reaches_meta_json_and_splits_the_next_start() {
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
    assert_eq!(without_targets(after), without_targets(before));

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
    m.stop.send("test").await.unwrap();
    m.run.await.unwrap().unwrap();
    assert_eq!(without_targets(new), old);
}
