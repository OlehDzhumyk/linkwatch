//! Task 0427 part b: the evidence routes (ADR 0018 D6). Rule 2: only an owner request writes the
//! `read/<key>` mark; a `View` guest and an open-view reader read and change nothing. A key with
//! `/` or `..` never names another file (404).

use super::guest_tests::{cookie, guest, start};
use super::test_util::{AUTH, TOK, guest_target, json, meta_at};
use super::*;
use std::io::Write;
use std::path::Path;

const BUNDLE: &str = include_str!("../../../testdata/compat/evidence/bundle-v1.json");
const INDEX: &str = include_str!("../../../testdata/compat/evidence/index-v1.json");
const KEY: &str = "outage-20260301T120000Z";

/// The sessions `s1` and [`DUAL`] by the ids that a guest has for them (task 0840).
const IDS: [(&str, &str); 2] = [("/s1/", "/20260225T061320Z/"), (DUAL, "20260115T100000Z")];

/// The session `s1` in `data_dir` with the pinned index and bundle, and the dirs that the run makes.
fn session(data_dir: &Path, index: &str, bundle: &str) -> PathBuf {
    let dir = data_dir.join("s1");
    let ev = dir.join("evidence");
    std::fs::create_dir_all(ev.join("read")).unwrap();
    let meta = meta_at("s1", None, chrono::DateTime::from_timestamp(1_772_000_000, 0).unwrap());
    std::fs::write(dir.join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();
    std::fs::write(ev.join("index.json"), index).unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(bundle.as_bytes()).unwrap();
    std::fs::write(ev.join(format!("{KEY}.json.gz")), gz.finish().unwrap()).unwrap();
    dir
}

fn mark(dir: &Path) -> PathBuf {
    dir.join("evidence").join("read").join(KEY)
}

async fn get_with(addr: SocketAddr, target: &str, extra: &str) -> (u16, String) {
    let (c, _, b) = super::pairing_route_tests::req(addr, "GET", target, &[extra], "").await;
    (c, b)
}

#[tokio::test]
async fn a_guest_get_leaves_no_read_mark_and_an_owner_get_makes_it() {
    let d = tempfile::tempdir().unwrap();
    let dir = session(d.path(), INDEX, BUNDLE);
    let (addr, _) = start(d.path(), false).await;
    let gc = cookie(&guest(addr, "guest-k7mq").await);
    let one = format!("/api/sessions/s1/evidence/{KEY}");
    for target in ["/api/sessions/s1/evidence", one.as_str()] {
        let (c, b) = get_with(addr, &guest_target(target, &IDS), &gc).await;
        assert_eq!(c, 200, "{target}: {b}");
    }
    let v = json(&get_with(addr, &guest_target(&one, &IDS), &gc).await.1);
    assert_eq!(
        (v["entry"]["key"].as_str(), v["bundle_state"].as_str(), v["entry"]["read"].as_bool()),
        (Some(KEY), Some("read"), Some(false))
    );
    assert!(!mark(&dir).exists(), "a guest GET wrote the read mark");
    let (c, b) = get_with(addr, &one, AUTH).await;
    assert_eq!(c, 200, "{b}");
    assert!(mark(&dir).exists(), "an owner GET makes the read mark");
    let list = json(&get_with(addr, &guest_target("/api/sessions/s1/evidence", &IDS), &gc).await.1);
    assert_eq!(list["entries"][0]["read"], true, "{list}");
    assert_eq!(std::fs::read_dir(dir.join("evidence").join("read")).unwrap().count(), 1, "only the mark of the owner GET");
}

/// Review 0685 r1 f1: the store writes the bundle, a guest reads it. No raw total of task 0685 is in the body.
#[tokio::test]
async fn a_guest_reads_a_written_bundle_without_the_new_wifi_totals() {
    // Invented numbers: each one is in the body only if its field is.
    const TOTALS: std::ops::RangeInclusive<u64> = 418_122_301..=418_122_312;
    let mut left = TOTALS;
    let mut n = || left.next().unwrap();
    let (frames, retries, failed) = (n(), n(), n());
    let station = serde_json::json!({"type": "wifi", "iface": "wlo1", "connected": true, "ack_signal_avg_dbm": -57, "tx_packets": n(),
        "rx_packets": n(), "tx_bytes": n(), "rx_bytes": n(), "tx_airtime_us": n(), "rx_airtime_us": n(),
        "tx_class_frames": {"be": frames}, "tx_class_retries": {"be": retries}, "tx_class_failed": {"be": failed}});
    let entry = serde_json::json!({"freq_mhz": 5180, "in_use": true, "busy_ms": 8, "ext_busy_ms": n(), "bss_rx_ms": n(), "scan_ms": n()});
    let survey = serde_json::json!({"type": "survey", "iface": "wlo1", "entries": [entry]});
    assert_eq!(left.next(), None, "each number has a field");

    let d = tempfile::tempdir().unwrap();
    let meta = meta_at("s1", None, chrono::DateTime::from_timestamp(1_772_000_000, 0).unwrap());
    let (store, _) = crate::store::open(d.path(), meta, &lw_config::Storage::default(), Live::new(), Arc::new(|| false)).await.unwrap();
    for line in [&station, &survey] {
        let rec: crate::model::Record = serde_json::from_value(line.clone()).unwrap();
        assert_eq!(serde_json::to_value(&rec).unwrap(), *line, "each name is a field");
        store.send(rec);
    }
    let at = chrono::Utc::now();
    let kind = crate::model::EvidenceKind::Mark;
    store.evidence(crate::store::evidence::Trigger { kind, onset: at, end: at, paths: Vec::new(), network_caused: None, live: None });
    store.close(serde_json::json!({})).await.unwrap();
    let data = d.path().to_path_buf();
    let wait = std::time::Duration::from_secs(60);
    let pending = tokio::task::spawn_blocking(move || crate::store::evidence::finish_bundles(&data, wait)).await.unwrap();
    assert_eq!(pending, 0, "the bundle is written");
    let key = crate::store::evidence::entries(&d.path().join("s1"))[0].key.clone();

    let (addr, _) = start(d.path(), false).await;
    let gc = cookie(&guest(addr, "guest-k7mq").await);
    let (c, b) = get_with(addr, &guest_target(&format!("/api/sessions/s1/evidence/{key}"), &IDS), &gc).await;
    assert_eq!(c, 200, "{b}");
    let wifi = &json(&b)["bundle"]["wifi"];
    assert_eq!(
        (&wifi[0]["ack_signal_avg_dbm"], &wifi[1]["entries"][0]["busy_ms"]),
        (&(-57).into(), &8.into()),
        "both lines are there: {b}"
    );
    let seen: Vec<u64> = TOTALS.filter(|n| b.contains(&n.to_string())).collect();
    assert!(seen.is_empty(), "a guest got the totals {seen:?}: {b}");
}

#[tokio::test]
async fn an_open_view_get_leaves_no_read_mark() {
    let d = tempfile::tempdir().unwrap();
    let dir = session(d.path(), INDEX, BUNDLE);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let opts = WebRouterOpts { open_view: true, ..Default::default() };
    let data = d.path().to_path_buf();
    tokio::spawn(serve_on_with_opts(listener, Live::new(), data, None, Some(TOK.to_string()), None, opts, std::future::pending()));
    let (c, b) = get_with(addr, &guest_target(&format!("/api/sessions/s1/evidence/{KEY}"), &IDS), "X-None: 1").await;
    assert_eq!(c, 200, "{b}");
    assert!(!mark(&dir).exists(), "an open-view GET wrote the read mark");
}

#[tokio::test]
async fn a_key_with_a_slash_or_dots_is_not_found() {
    let d = tempfile::tempdir().unwrap();
    session(d.path(), INDEX, BUNDLE);
    let (addr, _) = start(d.path(), false).await;
    for key in ["..", "..%2F..%2Fmeta.json", "a%2Fb", "outage-20260301T120000Z.json.gz", "outage-19990101T000000Z", "..%2Findex"] {
        let (c, b) = get_with(addr, &format!("/api/sessions/s1/evidence/{key}"), AUTH).await;
        assert_eq!(c, 404, "{key}: {b}");
    }
    assert!(std::fs::read_dir(d.path().join("s1/evidence/read")).unwrap().next().is_none(), "no mark for a refused key");
}

#[tokio::test]
async fn a_higher_version_is_shown_as_a_newer_bundle_format_and_skipped() {
    let d = tempfile::tempdir().unwrap();
    session(d.path(), &INDEX.replacen("\"v\": 1", "\"v\": 2", 1), BUNDLE);
    let (addr, _) = start(d.path(), false).await;
    let (c, b) = get_with(addr, "/api/sessions/s1/evidence", AUTH).await;
    assert_eq!(c, 200, "a newer index is no error: {b}");
    let v = json(&b);
    assert_eq!((v["newer_format"].as_u64(), v["entries"].as_array().map(Vec::len)), (Some(2), Some(0)), "{b}");

    let d = tempfile::tempdir().unwrap();
    let dir = session(d.path(), INDEX, &BUNDLE.replacen("\"v\": 1", "\"v\": 3", 1));
    let (addr, _) = start(d.path(), false).await;
    let (c, b) = get_with(addr, &format!("/api/sessions/s1/evidence/{KEY}"), AUTH).await;
    assert_eq!(c, 200, "a newer bundle is no error: {b}");
    let v = json(&b);
    assert_eq!(
        (v["bundle_state"].as_str(), v["newer_format"].as_u64(), v["bundle"].is_null()),
        (Some("newer_format"), Some(3), true),
        "{b}"
    );
    assert!(!mark(&dir).exists(), "a skipped bundle is not read");
}

/// The wlo1 network outage 10:01:40-10:01:50 of `synthetic-dual-path`: a row of the incident table.
const LISTED: &str = "outage-20260115T100140Z";
/// The observer incident at 10:07:35: never a row of the table.
const NOT_LISTED: &str = "outage-20260115T100735Z";
const DUAL: &str = "synthetic-dual-path";

/// A copy of `synthetic-dual-path` in `data_dir` with 2 bundles (LISTED, NOT_LISTED) and the dirs
/// of the run.
fn dual_path(data_dir: &Path) -> PathBuf {
    let dir = data_dir.join(DUAL);
    std::fs::create_dir_all(&dir).unwrap();
    for e in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/golden").join(DUAL)).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, dir.join(p.file_name().unwrap())).unwrap();
    }
    let ev = dir.join("evidence");
    std::fs::create_dir_all(ev.join("read")).unwrap();
    let entry = |key: &str, at: &str| {
        let t: chrono::DateTime<chrono::Utc> = at.parse().unwrap();
        let s = chrono::TimeDelta::seconds(30);
        serde_json::json!({ "key": key, "kind": "outage", "from": t - s, "to": t + s, "onset": t, "paths": ["wlo1"],
                            "status": "written", "report_state": "not_made" })
    };
    let index =
        serde_json::json!({ "v": 1, "entries": [entry(LISTED, "2026-01-15T10:01:40Z"), entry(NOT_LISTED, "2026-01-15T10:07:35Z")] });
    std::fs::write(ev.join("index.json"), index.to_string()).unwrap();
    for key in [LISTED, NOT_LISTED] {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(BUNDLE.as_bytes()).unwrap();
        std::fs::write(ev.join(format!("{key}.json.gz")), gz.finish().unwrap()).unwrap();
    }
    dir
}

fn marked(dir: &Path, key: &str) -> bool {
    dir.join("evidence/read").join(key).exists()
}

/// Review 0427b r1 f6 (ADR 0018 D6 rule 2): only an `admin` pack of an owner writes read marks, and
/// only of the bundles it gives (f4: the listed incidents). A guest `admin` pack and an owner `isp`
/// pack write none.
#[tokio::test]
async fn only_an_owner_admin_pack_marks_its_bundles_as_read() {
    let d = tempfile::tempdir().unwrap();
    let dir = dual_path(d.path());
    let (addr, _) = start(d.path(), false).await;
    let gc = cookie(&guest(addr, "guest-p3xw").await);
    let pack = |audience: &str| format!("/api/support-report?sessions={DUAL}&audience={audience}&format=json");
    for (who, auth, audience) in [("guest", gc.as_str(), "admin"), ("owner", AUTH, "isp")] {
        let target = if auth == AUTH { pack(audience) } else { guest_target(&pack(audience), &IDS) };
        let (c, b) = get_with(addr, &target, auth).await;
        assert_eq!(c, 200, "{who} {audience}: {b}");
        assert!(!marked(&dir, LISTED), "a {who} {audience} pack wrote a read mark");
    }
    let (c, b) = get_with(addr, &pack("admin"), AUTH).await;
    assert_eq!(c, 200, "{b}");
    let keys: Vec<String> =
        json(&b)["evidence"].as_array().into_iter().flatten().filter_map(|e| e["key"].as_str().map(String::from)).collect();
    assert_eq!(keys, [LISTED], "the bundles of the listed incidents only");
    assert_eq!((marked(&dir, LISTED), marked(&dir, NOT_LISTED)), (true, false), "the owner admin pack marks the bundles it gives");
}

/// Review 0427b r1 f3: a read mark that cannot be written (`evidence/read` is a file) never fails
/// the read: the owner GET of a bundle and the owner `admin` pack still answer with the data.
#[tokio::test]
async fn a_read_mark_that_cannot_be_written_never_fails_the_read() {
    let d = tempfile::tempdir().unwrap();
    let dir = dual_path(d.path());
    let read = dir.join("evidence/read");
    std::fs::remove_dir(&read).unwrap();
    std::fs::write(&read, "").unwrap();
    let (addr, _) = start(d.path(), false).await;
    let (c, b) = get_with(addr, &format!("/api/sessions/{DUAL}/evidence/{LISTED}"), AUTH).await;
    assert_eq!(c, 200, "{b}");
    assert_eq!((json(&b)["bundle_state"].as_str(), json(&b)["entry"]["read"].as_bool()), (Some("read"), Some(false)), "{b}");
    let (c, b) = get_with(addr, &format!("/api/support-report?sessions={DUAL}&audience=admin&format=json"), AUTH).await;
    assert_eq!(c, 200, "{b}");
    assert_eq!(json(&b)["evidence"][0]["key"], LISTED, "{b}");
}
