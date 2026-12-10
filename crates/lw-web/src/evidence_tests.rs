//! Task 0427 part b: the evidence routes (ADR 0018 D6). Rule 2: only an owner request writes the
//! `read/<key>` mark; a `View` guest and an open-view reader read and change nothing. A key with
//! `/` or `..` never names another file (404).

use super::guest_tests::{cookie, guest, start};
use super::test_util::{AUTH, TOK, json, meta_at};
use super::*;
use std::io::Write;
use std::path::Path;

const BUNDLE: &str = include_str!("../../../testdata/compat/evidence/bundle-v1.json");
const INDEX: &str = include_str!("../../../testdata/compat/evidence/index-v1.json");
const KEY: &str = "outage-20260301T120000Z";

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
        let (c, b) = get_with(addr, target, &gc).await;
        assert_eq!(c, 200, "{target}: {b}");
    }
    let v = json(&get_with(addr, &one, &gc).await.1);
    assert_eq!(
        (v["entry"]["key"].as_str(), v["bundle_state"].as_str(), v["entry"]["read"].as_bool()),
        (Some(KEY), Some("read"), Some(false))
    );
    assert!(!mark(&dir).exists(), "a guest GET wrote the read mark");
    let (c, b) = get_with(addr, &one, AUTH).await;
    assert_eq!(c, 200, "{b}");
    assert!(mark(&dir).exists(), "an owner GET makes the read mark");
    let list = json(&get_with(addr, "/api/sessions/s1/evidence", &gc).await.1);
    assert_eq!(list["entries"][0]["read"], true, "{list}");
    assert_eq!(std::fs::read_dir(dir.join("evidence").join("read")).unwrap().count(), 1, "only the mark of the owner GET");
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
    let (c, b) = get_with(addr, &format!("/api/sessions/s1/evidence/{KEY}"), "X-None: 1").await;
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
