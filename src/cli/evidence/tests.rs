//! `linkwatch evidence` (task 0427 part b): which session and key the arguments name, exit 1 when
//! nothing is found, and the read mark only where the dirs are there. The pinned v1 index is the
//! data; a bundle file is in the loader and web tests.

use super::*;

const INDEX: &str = include_str!("../../../testdata/compat/evidence/index-v1.json");

/// A session `id` started at `started` (RFC 3339); with `index` in `evidence/`, and `read/` when `read_dir`.
fn session(data_dir: &Path, id: &str, started: &str, index: Option<&str>, read_dir: bool) -> PathBuf {
    let dir = data_dir.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let meta = format!(r#"{{"v":1,"session":"{id}","started":"{started}","host":"h","version":"0","config":{{}}}}"#);
    std::fs::write(dir.join("meta.json"), meta).unwrap();
    if let Some(i) = index {
        std::fs::create_dir_all(dir.join("evidence")).unwrap();
        std::fs::write(dir.join("evidence/index.json"), i).unwrap();
    }
    if read_dir {
        std::fs::create_dir_all(dir.join("evidence/read")).unwrap();
    }
    dir
}

fn two_sessions() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    session(d.path(), "old", "2026-02-01T00:00:00Z", None, false);
    session(d.path(), "new", "2026-03-01T00:00:00Z", Some(INDEX), true);
    d
}

#[test]
fn no_session_named_lists_the_newest_one() {
    let d = two_sessions();
    let (out, found) = run(d.path(), None, None, Format::Text).unwrap();
    assert!(found, "{out}");
    assert!(out.starts_with("new: 3 evidence entries"), "{out}");
    assert!(out.contains("outage-20260301T120000Z-2") && out.contains("not_written (daily_limit)"), "{out}");
    assert!(out.contains("report part not made yet") || out.contains("the report part was not made"), "{out}");
    let (json, _) = run(d.path(), Some("new"), None, Format::Json).unwrap();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["entries"].as_array().map(Vec::len), Some(3), "{json}");
    assert_eq!(v["entries"][2]["status"], "pending", "an open incident is listed as pending: {json}");
}

#[test]
fn an_old_session_without_an_evidence_dir_lists_nothing_and_writes_nothing() {
    let d = two_sessions();
    let (out, found) = run(d.path(), Some("old"), None, Format::Text).unwrap();
    assert_eq!((out.as_str(), found), ("old: no evidence bundles\n", true));
    assert!(!d.path().join("old/evidence").exists(), "a reader made the evidence dir");
}

#[test]
fn one_key_alone_is_a_bundle_of_the_newest_session() {
    let d = two_sessions();
    let (out, found) = run(d.path(), Some("mark-20260301T130000Z"), None, Format::Text).unwrap();
    assert!(found, "{out}");
    assert!(out.contains("status: pending") && out.contains("bundle: no file"), "{out}");
    assert!(out.contains("the report lists no incident at this time"), "{out}");
    assert!(std::fs::read_dir(d.path().join("new/evidence/read")).unwrap().next().is_none(), "no mark without a bundle");
}

#[test]
fn a_bad_or_unknown_name_is_not_found() {
    let d = two_sessions();
    for (first, key) in [
        (Some("new"), Some("../meta")),
        (Some("new"), Some("a/b")),
        (Some("new"), Some("outage-19990101T000000Z")),
        (Some("nope"), None),
        (Some("../new"), Some("outage-20260301T120000Z")),
    ] {
        let (out, found) = run(d.path(), first, key, Format::Text).unwrap();
        assert!(!found, "{first:?} {key:?}: {out}");
    }
    let empty = tempfile::tempdir().unwrap();
    assert!(!run(empty.path(), None, None, Format::Json).unwrap().1, "no session at all");
}

#[test]
fn a_newer_index_is_named_and_skipped() {
    let d = tempfile::tempdir().unwrap();
    session(d.path(), "s", "2026-03-01T00:00:00Z", Some(&INDEX.replacen("\"v\": 1", "\"v\": 2", 1)), true);
    let (out, found) = run(d.path(), Some("s"), None, Format::Text).unwrap();
    assert_eq!((out.as_str(), found), ("s: the evidence index is of a newer bundle format (v 2): skipped\n", true));
}

#[test]
fn the_pack_input_takes_every_entry_of_the_named_sessions() {
    let d = two_sessions();
    let cfg = Config { data_dir: d.path().to_path_buf(), ..Config::default() };
    let ev = pack_input(&cfg, &[], Audience::Isp, true).unwrap();
    assert_eq!((ev.lines, ev.views.len()), (true, 3), "the newest session");
    assert_eq!(pack_input(&cfg, &["old".into()], Audience::Admin, false).unwrap().views.len(), 0);
}
