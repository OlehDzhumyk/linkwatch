//! Tasks 0662 and 0698: the adapters that the run reads reach `meta.json`. Made-up names and numbers.

use super::*;
use crate::model::AdapterId;
use serde_json::{Value, json};

/// The adapter of `iface` read at the minute `min`, with the kernel release `kernel`.
fn read_at(min: u32, iface: &str, kernel: &str) -> AdapterId {
    let since = format!("2026-12-01T01:{min:02}:00Z");
    serde_json::from_value(json!({"iface": iface, "since": since, "kernel": kernel, "driver": "d", "vendor": "8086"})).unwrap()
}

/// Opens the session `s1` in `d`, gives it each batch of `batches`, closes it and returns its meta.
async fn run(d: &Path, batches: &[&[AdapterId]]) -> Value {
    let (store, _) = open(d, synth::meta("s1", Utc::now()), &Storage::default(), (), Arc::new(|| false)).await.unwrap();
    for batch in batches {
        store.add_adapters(batch.to_vec());
    }
    store.close(json!({})).await.unwrap();
    read::read_json_file(&d.join("s1").join(META_FILE)).unwrap()
}

fn kernels(meta: &Value) -> Vec<(String, String)> {
    let text = |a: &Value, key: &str| a[key].as_str().unwrap_or("not read").to_string();
    meta["adapters"].as_array().unwrap().iter().map(|a| (text(a, "iface"), text(a, "kernel"))).collect()
}

/// A session of an older version goes on: it gets the adapters of now, and the time before stays
/// "not known". A restart on the same adapter confirms it once (task 0698). Another kernel is one more entry.
#[tokio::test]
async fn a_continued_session_keeps_each_adapter_with_its_time() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("s1").join(META_FILE);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut old = serde_json::to_value(synth::meta("s1", Utc::now())).unwrap();
    assert!(old.get("adapters").is_none(), "the meta of an older version");
    old["from_a_newer_version"] = json!(true);
    fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();

    let first = run(d.path(), &[&[read_at(1, "eth0", "6.8")], &[read_at(1, "wlo1", "6.8")]]).await;
    let pair = |iface: &str, kernel: &str| (iface.to_string(), kernel.to_string());
    assert_eq!(kernels(&first), [pair("eth0", "6.8"), pair("wlo1", "6.8")]);
    let meta: SessionMeta = serde_json::from_value(first.clone()).unwrap();
    assert_eq!(meta.adapter_at("eth0", "2026-12-01T01:00:00Z".parse().unwrap()), None, "not known before the first read");
    let mut rest = first.clone();
    rest.as_object_mut().unwrap().remove("adapters");
    assert_eq!(rest, old, "every other field stays");

    let again = run(d.path(), &[&[read_at(5, "eth0", "6.8"), read_at(5, "wlo1", "6.8")]]).await;
    assert_eq!(kernels(&again)[2..], [pair("eth0", "6.8"), pair("wlo1", "6.8")], "a restart on the same adapters");

    let unread = AdapterId { kernel: None, ..read_at(20, "eth0", "") };
    let last = run(d.path(), &[&[read_at(10, "eth0", "6.9")], &[unread]]).await;
    assert_eq!(kernels(&last)[4..], [pair("eth0", "6.9"), pair("eth0", "not read")], "each change has its entry");
    assert_eq!(last["adapters"][0], first["adapters"][0], "a stored entry never changes");
}

/// A host that changes its adapter all day does not fill `meta.json`: the newest entries stay.
#[tokio::test]
async fn the_list_of_adapters_has_a_limit() {
    let d = tempfile::tempdir().unwrap();
    let many: Vec<AdapterId> = (0..70).map(|n| read_at(n % 60, "eth0", &format!("6.{n}"))).collect();
    let kept = kernels(&run(d.path(), &[&many]).await);
    assert_eq!((kept.len(), kept[0].1.as_str(), kept[63].1.as_str()), (64, "6.6", "6.69"));
}

/// The minute of the entry that holds for `eth0` at the minute `min`.
fn since_at(meta: &Value, min: u32) -> String {
    let meta: SessionMeta = serde_json::from_value(meta.clone()).unwrap();
    let at = format!("2026-12-01T01:{min:02}:00Z").parse().unwrap();
    meta.adapter_at("eth0", at).unwrap().since.format("%M").to_string()
}

/// Each run confirms the adapter once: `since` is then in that run. Before the first read of a run,
/// also after a reboot into another kernel, the entry that holds is of an earlier run.
#[tokio::test]
async fn a_reader_sees_whether_the_run_confirmed_the_adapter() {
    let d = tempfile::tempdir().unwrap();
    run(d.path(), &[&[read_at(1, "eth0", "6.8")], &[read_at(3, "eth0", "6.8")]]).await;
    // The second run starts at the minute 10; the third one, in another kernel, at the minute 20.
    run(d.path(), &[&[read_at(11, "eth0", "6.8")]]).await;
    let meta = run(d.path(), &[&[read_at(21, "eth0", "6.9")]]).await;
    let since = [5, 10, 12, 20, 22].map(|min| since_at(&meta, min));
    assert_eq!(since, ["01", "01", "11", "11", "21"]);
}

/// A path that changes all day takes no entry of a stable path, not in one run and not over two.
#[tokio::test]
async fn a_path_that_changes_often_keeps_the_entries_of_the_others() {
    let d = tempfile::tempdir().unwrap();
    let flap: Vec<AdapterId> = (0..70).map(|n| read_at(n % 60, "eth1", &format!("6.{n}"))).collect();
    run(d.path(), &[&[read_at(0, "eth0", "6.8")], &flap]).await;
    let kept = kernels(&run(d.path(), &[&flap]).await);
    let of = |iface: &str| kept.iter().filter(|(i, _)| i == iface).count();
    assert_eq!((of("eth0"), of("eth1")), (1, 64));
}

/// A session with many restarts loses old confirmations first, and no change of the adapter.
#[tokio::test]
async fn restarts_do_not_push_out_a_change_of_the_adapter() {
    let d = tempfile::tempdir().unwrap();
    run(d.path(), &[&[read_at(0, "eth0", "old")]]).await;
    let mut meta = Value::Null;
    for n in 0..70 {
        meta = run(d.path(), &[&[read_at(1 + n % 50, "eth0", "new")]]).await;
    }
    let kept = kernels(&meta);
    assert_eq!((kept.len(), kept[0].1.as_str(), kept[1].1.as_str()), (64, "old", "new"));
    assert_eq!(meta["adapters"][63]["since"], "2026-12-01T01:20:00Z", "the newest confirmation stays");
}

/// An adapter that flaps all day: equal values take no memory, other values take a limited one.
#[test]
fn the_memory_for_adapters_has_a_limit() {
    let mut fill = crate::meta::MetaFill::default();
    assert!(fill.add_adapter(read_at(0, "eth0", "6.8")));
    assert!((1..50).all(|min| !fill.add_adapter(read_at(min, "eth0", "6.8"))), "the same adapter again");
    for n in 0..1000 {
        assert!(fill.add_adapter(read_at(0, "eth1", ["a", "b"][n % 2])));
    }
    assert_eq!(fill.adapters.len(), 1 + 64);
}

/// `meta.json` cannot be written, as on a full disk: it stays as it was and the run goes on. The
/// adapter is written once when a write works again.
#[tokio::test]
async fn an_adapter_waits_for_a_disk_that_is_full() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("s1").join(META_FILE);
    let first = run(d.path(), &[&[read_at(1, "eth0", "6.8")]]).await;
    let bytes = fs::read(&path).unwrap();

    let (store, _) = open(d.path(), synth::meta("s1", Utc::now()), &Storage::default(), (), Arc::new(|| false)).await.unwrap();
    // A directory in the place of the temporary file: each write of `meta.json` fails.
    let block = d.path().join("s1").join(format!("{META_FILE}.tmp"));
    fs::create_dir(&block).unwrap();
    store.add_adapters(vec![read_at(11, "eth0", "6.8")]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(store.writer_alive());
    assert_eq!(fs::read(&path).unwrap(), bytes, "the file stays whole");
    fs::remove_dir(&block).unwrap();
    store.close(json!({})).await.unwrap();
    let meta: Value = read::read_json_file(&path).unwrap();
    assert_eq!(kernels(&meta).len(), 2, "written once");
    assert_eq!((&meta["adapters"][0], since_at(&meta, 12).as_str()), (&first["adapters"][0], "11"));
}
