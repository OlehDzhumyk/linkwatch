//! `linkwatch evidence` (task 0427 part b): which session and key the arguments name, exit 1 when
//! nothing is found, and the read mark only where the dirs are there. The pinned v1 index is the
//! data; a bundle file is in the loader and web tests.

use super::*;
use lw_support_report::{SupportFormat, SupportOpts};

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

/// Task 0563: a "not found" text has no data folder path and no point (a person pastes it into a
/// bug report). Rows: no session at all, with an absolute and a relative data folder and with a key
/// alone; a key that the newest or the named session does not have.
#[test]
fn a_not_found_text_has_no_data_folder_path_and_no_point() {
    const KEY: &str = "outage-19990101T000000Z";
    const ID: &str = "20260301T000000Z_kitchen";
    let d = tempfile::tempdir().unwrap();
    let (empty, full) = (d.path().join("lw-anna"), d.path().join("lw-anna-2"));
    session(&full, ID, "2026-03-01T00:00:00Z", Some(INDEX), true);
    let no_session = format!("no sessions in the data folder ({})\n", lw_store::session_id::WHICH_DATA_DIR);
    let no_bundle = format!("no bundle {KEY} in 20260301T000000Z\n");
    for (data_dir, first, key, want) in [
        (empty.as_path(), None, None, &no_session),
        (Path::new("lw-anna/data"), None, None, &no_session),
        (empty.as_path(), Some(KEY), None, &no_session),
        (full.as_path(), Some(KEY), None, &no_bundle),
        (full.as_path(), Some(ID), Some(KEY), &no_bundle),
    ] {
        let (out, found) = run(data_dir, first, key, Format::Text).unwrap();
        assert_eq!((&out, found), (want, false), "{first:?} {key:?}");
    }
}

#[test]
fn a_newer_index_is_named_and_skipped() {
    let d = tempfile::tempdir().unwrap();
    session(d.path(), "s", "2026-03-01T00:00:00Z", Some(&INDEX.replacen("\"v\": 1", "\"v\": 2", 1)), true);
    let (out, found) = run(d.path(), Some("s"), None, Format::Text).unwrap();
    assert_eq!((out.as_str(), found), ("s: the evidence index is of a newer bundle format (v 2): skipped\n", true));
}

/// The wlo1 network outage 10:01:40-10:01:50 of `synthetic-dual-path`: a row of the incident table.
const LISTED: &str = "outage-20260115T100140Z";
/// The observer incident at 10:07:35: never a row of the table.
const NOT_LISTED: &str = "outage-20260115T100735Z";

/// A copy of `synthetic-dual-path` in a data folder, with an evidence index of 2 bundles (LISTED and
/// NOT_LISTED; `bundle.json.gz` is a small v1 bundle with one log fact) and the dirs of the run.
fn session_with_bundles() -> (tempfile::TempDir, PathBuf) {
    let data = tempfile::tempdir().unwrap();
    let session = data.path().join("synthetic-dual-path");
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/golden/synthetic-dual-path");
    std::fs::create_dir_all(&session).unwrap();
    for e in std::fs::read_dir(golden).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, session.join(p.file_name().unwrap())).unwrap();
    }
    let ev = session.join("evidence");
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
        std::fs::write(ev.join(format!("{key}.json.gz")), include_bytes!("bundle.json.gz")).unwrap();
    }
    (data, session)
}

/// Review 0427b r1 f4, f5, f12 (ADR 0018 D6): `support-report` takes the bundles of the incidents it
/// lists from the sessions it loads; an `admin` pack marks them as read only after it is built.
#[test]
fn a_pack_carries_the_bundles_of_its_listed_incidents_and_an_admin_pack_marks_them_after_it_is_built() {
    let (data, session) = session_with_bundles();
    let cfg = Config { data_dir: data.path().into(), ..Default::default() };
    let marked = |k: &str| session.join("evidence/read").join(k).exists();
    let opts = |audience| SupportOpts { audience, ..Default::default() };
    let out = crate::cli::reports::support_report_text(&cfg, vec![], &opts(Audience::Isp), SupportFormat::Json, None, false).unwrap();
    let pack: serde_json::Value = serde_json::from_str(&out).unwrap();
    let keys: Vec<&str> = pack["evidence"].as_array().into_iter().flatten().filter_map(|e| e["key"].as_str()).collect();
    assert_eq!(keys, [LISTED], "the newest session, the listed incident only");
    assert!(!marked(LISTED), "an isp pack writes no read mark");
    let nine = vec!["synthetic-dual-path".to_string(); 9];
    assert!(crate::cli::reports::support_report_text(&cfg, nine, &opts(Audience::Admin), SupportFormat::Text, None, false).is_err());
    assert!(!marked(LISTED), "a pack that failed wrote a read mark");
    let text = crate::cli::reports::support_report_text(
        &cfg,
        vec!["synthetic-dual-path".into()],
        &opts(Audience::Admin),
        SupportFormat::Text,
        None,
        false,
    )
    .unwrap();
    assert!(text.contains("firmware_restart"), "{text}");
    assert_eq!((marked(LISTED), marked(NOT_LISTED)), (true, false), "the admin pack marks the bundles it gives");
}
