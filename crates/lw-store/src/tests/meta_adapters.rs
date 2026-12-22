//! Task 0662: the adapters that the run reads reach `meta.json`. Made-up names and numbers.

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
/// "not known". A restart on the same adapter writes nothing. Another kernel is one more entry.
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

    let bytes = fs::read(&path).unwrap();
    run(d.path(), &[&[read_at(5, "eth0", "6.8"), read_at(5, "wlo1", "6.8")]]).await;
    assert_eq!(fs::read(&path).unwrap(), bytes, "a restart on the same adapters");

    let unread = AdapterId { kernel: None, ..read_at(20, "eth0", "") };
    let last = run(d.path(), &[&[read_at(10, "eth0", "6.9")], &[unread]]).await;
    assert_eq!(kernels(&last)[2..], [pair("eth0", "6.9"), pair("eth0", "not read")], "each change has its entry");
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
