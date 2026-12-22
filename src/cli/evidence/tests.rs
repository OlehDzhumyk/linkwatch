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

/// Folders of mode 0000 until the end of the test: the clean-up must read them.
#[cfg(unix)]
struct Closed(PathBuf);

#[cfg(unix)]
fn set_mode(dir: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
impl Closed {
    fn new(dir: PathBuf) -> Self {
        set_mode(&dir, 0o000);
        Self(dir)
    }
}

#[cfg(unix)]
impl Drop for Closed {
    fn drop(&mut self) {
        set_mode(&self.0, 0o700);
    }
}

/// Task 0604: a session that the user may not read is "permission denied" with the text of the
/// report commands, never "no session" and never a bundle key of the newest session. Each argument:
/// with all folders readable, then with the older sessions, the newest one, and the data folder
/// closed. `None`: permission denied.
#[cfg(unix)]
#[test]
fn a_closed_session_is_permission_denied_and_not_a_bundle_key() {
    const DENIED: &str = "permission denied: run with sudo, or as a member of the linkwatch group";
    // The id is all letters and digits, so it is a possible bundle key too.
    const OLD: &str = "20260201T000000Z";
    const NEW: &str = "20260301T000000Z";
    // Also the exact key of a bundle of the newest session, and the start of `KEY`.
    const PREFIX: &str = "outage-20260301T120000Z";
    const KEY: &str = "outage-20260301T120000Z-2";
    let d = tempfile::tempdir().unwrap();
    let old = session(d.path(), OLD, "2026-02-01T00:00:00Z", None, false);
    let prefix = session(d.path(), PREFIX, "2026-02-02T00:00:00Z", None, false);
    let new = session(d.path(), NEW, "2026-03-01T00:00:00Z", Some(INDEX), true);
    let old_path = old.to_str().unwrap().to_owned();
    let gone = d.path().join("gone").to_str().unwrap().to_owned();
    let no_session = format!("no session {gone}");
    let no_bundle = format!("no bundle nope in {NEW}");
    let ok = |text| Some((true, text));
    let not_found = |text| Some((false, text));
    type Want<'a> = Option<(bool, &'a str)>;
    type Row<'a> = (&'a str, Option<&'a str>, [Want<'a>; 4]);
    let bundle = "status:";
    let rows: [Row<'_>; 7] = [
        (&old_path, None, [ok("no evidence bundles"), None, ok("no evidence bundles"), None]),
        (OLD, None, [ok("no evidence bundles"), None, ok("no evidence bundles"), None]),
        (OLD, Some(KEY), [not_found("no bundle"), None, not_found("no bundle"), None]),
        (PREFIX, None, [ok("no evidence bundles"), None, ok("no evidence bundles"), None]),
        (KEY, None, [ok(bundle), ok(bundle), None, None]),
        ("nope", None, [not_found(&no_bundle), not_found(&no_bundle), None, None]),
        (&gone, None, [not_found(&no_session), not_found(&no_session), not_found(&no_session), None]),
    ];
    let closed: [&[&PathBuf]; 4] = [&[], &[&old, &prefix], &[&new], &[&d.path().to_path_buf()]];
    for (i, dirs) in closed.into_iter().enumerate() {
        let _closed: Vec<Closed> = dirs.iter().map(|p| Closed::new(p.to_path_buf())).collect();
        for (first, key, wants) in &rows {
            let (out, found) = run(d.path(), Some(first), *key, Format::Text).unwrap();
            match wants[i] {
                Some((want_found, text)) => {
                    assert!(found == want_found && out.contains(text) && !out.contains("permission denied"), "{i} {first} {key:?}: {out}");
                }
                None => assert!(!found && out.starts_with(DENIED), "{i} {first} {key:?}: {out}"),
            }
        }
    }
    // The same text as a report command.
    let _closed = Closed::new(old);
    let cfg = Config { data_dir: d.path().into(), ..Default::default() };
    for arg in [old_path.as_str(), OLD] {
        let report =
            crate::cli::reports::support_report_text(&cfg, vec![arg.into()], &SupportOpts::default(), SupportFormat::Text, None, false);
        assert_eq!(run(d.path(), Some(arg), None, Format::Text).unwrap(), (format!("{}\n", report.unwrap_err()), false));
    }
    // A missing data folder is no permission problem.
    let missing = d.path().join("missing");
    for arg in [None, Some(OLD), Some(KEY), Some(gone.as_str())] {
        let (out, found) = run(&missing, arg, None, Format::Text).unwrap();
        assert!(!found && !out.contains("permission denied"), "{arg:?}: {out}");
    }
}

/// The system for a user who may not search the current folder (`sudo -u linkwatch` in a home folder
/// of mode 0700): "denied" for each relative path.
const CLOSED_HERE: Probe = Probe {
    is_dir: |d| d.is_absolute() && d.is_dir(),
    read: |d| if d.is_absolute() { access::probe(d) } else { no_relative(d) },
    look: no_relative,
};
/// Each name in the current folder is a link to a session in a closed folder.
const LINKS_HERE: Probe = Probe { look: |_| Ok(()), ..CLOSED_HERE };

fn no_relative(d: &Path) -> std::io::Result<()> {
    use std::io::ErrorKind::{NotFound, PermissionDenied};
    // The system looks at no folder for an empty path.
    Err(if d.as_os_str().is_empty() { NotFound } else { PermissionDenied }.into())
}

/// Tasks 0604 and 0606: what `evidence` and the report commands say for each argument, in a current
/// folder that is open (the one of the test), closed, or has links to a closed session.
#[test]
fn the_text_names_the_true_reason_for_each_argument_and_current_folder() {
    const KEY: &str = "outage-20260301T120000Z-2";
    /// A relative path to a session that is there.
    const HERE: &str = "testdata/golden/synthetic-dual-path";
    const FOUND: &str = "";
    const DENIED: &str = "permission denied: run with sudo";
    const NO_SESSION: &str = "no session ";
    const NO_BUNDLE: &str = "no bundle ";
    const NOT_THERE: &str = "session not found: no such folder, and no such id";
    const NOT_SEARCHED: &str = "session not found: you may not search the current folder, and there is no such id";
    let d = two_sessions();
    let new = d.path().join("new");
    let gone = d.path().join("gone");
    // Argument; `evidence`, then a report command, each with the current folder open, closed, with links.
    let rows = [
        ("new", [FOUND; 3], [FOUND; 3]),
        ("new/", [FOUND; 3], [FOUND; 3]),
        ("./new", [FOUND; 3], [FOUND; 3]),
        (new.to_str().unwrap(), [FOUND; 3], [FOUND; 3]),
        // The session is under the data folder, but a path with `..` is never looked for there.
        ("old/../new", [NO_SESSION, DENIED, DENIED], [NOT_THERE, DENIED, DENIED]),
        (gone.to_str().unwrap(), [NO_SESSION; 3], [NOT_THERE; 3]),
        (KEY, [FOUND; 3], [NOT_THERE, NOT_SEARCHED, DENIED]),
        ("nope", [NO_BUNDLE, NO_BUNDLE, DENIED], [NOT_THERE, NOT_SEARCHED, DENIED]),
        ("no.key", [NO_SESSION, NOT_SEARCHED, DENIED], [NOT_THERE, NOT_SEARCHED, DENIED]),
        ("nope/", [NO_SESSION, DENIED, DENIED], [NOT_THERE, DENIED, DENIED]),
        ("./nope", [NO_SESSION, DENIED, DENIED], [NOT_THERE, DENIED, DENIED]),
        ("a/nope", [NO_SESSION, DENIED, DENIED], [NOT_THERE, DENIED, DENIED]),
        (HERE, [FOUND, DENIED, DENIED], [FOUND, DENIED, DENIED]),
    ];
    let evidence = |arg: &str, probe| match target(d.path(), Some(arg), None, probe) {
        Target::NotFound(e) => e,
        Target::One(dir, key) if evidence::one(&dir, &key).unwrap().is_none() => NO_BUNDLE.into(),
        Target::One(..) | Target::List(_) => FOUND.into(),
    };
    let report = |arg: &str, probe| access::named(d.path(), arg, probe).map_or_else(|e| reports::no_session_text(e, arg), |_| FOUND.into());
    let mut wrong = Vec::new();
    let mut check = |what: &str, got: String, want: &str| {
        if (want.is_empty() && !got.is_empty()) || !got.starts_with(want) {
            wrong.push(format!("{what}: {got:?}, not {want:?}"));
        }
    };
    for (i, probe) in [reports::PROBE, CLOSED_HERE, LINKS_HERE].into_iter().enumerate() {
        for (arg, by_evidence, by_report) in &rows {
            check(&format!("evidence {arg}, folder {i}"), evidence(arg, probe), by_evidence[i]);
            check(&format!("report {arg}, folder {i}"), report(arg, probe), by_report[i]);
        }
        // No folder of a session: the current folder, the one above it, nothing.
        for arg in [".", "..", "./", "./.", "old/.."] {
            check(&format!("evidence {arg:?}, folder {i}"), evidence(arg, probe), [NO_SESSION, DENIED, DENIED][i]);
        }
        check(&format!("evidence \"\", folder {i}"), evidence("", probe), NO_SESSION);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(target(d.path(), Some(KEY), None, CLOSED_HERE), Target::One(new.clone(), KEY.into()));
    assert_eq!(target(d.path(), Some("new"), None, CLOSED_HERE), Target::List(new));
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
