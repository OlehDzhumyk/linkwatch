//! Task 0555 (review 0552 r1 f1): a line about a file of a session names it by the time stamp and
//! the file name. The path holds the data directory and the point, a place in the home, and the
//! journal goes into public bug reports. Names are invented.

use super::capture::{Lines, capture};
use crate::claim::{claim, compress_claimed};
use crate::recover::recover_session;
use std::path::{Path, PathBuf};
use std::{fs, io};
use tracing::Level;

/// The second session of one second at a point: `20261201T101010Z-2` is its stamp.
pub(crate) const SESSION: &str = "20261201T101010Z_kitchen-wifi-2";
pub(crate) const STAMP: &str = "20261201T101010Z-2";

/// One visible line holds `message` and names the file as `want`; no visible line holds the point
/// or the data directory; the full path is at DEBUG.
pub(crate) fn assert_named(lines: &Lines, data_dir: &Path, message: &str, want: &str, full: &Path) {
    let shown = lines.visible();
    let named: Vec<_> = shown.iter().filter(|l| l.contains(message)).collect();
    assert_eq!(named.len(), 1, "{message}: {shown:?}");
    assert!(named[0].contains(&format!("={want} ")), "{want}: {named:?}");
    for l in &shown {
        assert_hidden(l, data_dir);
    }
    let full = format!("={} ", full.display());
    let debug = lines.lines().into_iter().any(|(level, l)| level == Level::DEBUG && l.contains(&full));
    assert!(debug, "the full path is not at DEBUG: {full}");
}

/// `text` holds neither the point nor the data directory.
pub(crate) fn assert_hidden(text: &str, data_dir: &Path) {
    assert!(!text.contains("kitchen") && !text.contains(data_dir.to_string_lossy().as_ref()), "a point or a path: {text}");
}

/// A data directory with [`SESSION`] and one day file in it: the directory, the session, the file.
fn day_file(text: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let session = d.path().join(SESSION);
    fs::create_dir(&session).unwrap();
    let src = session.join("events-20261201.jsonl");
    fs::write(&src, text).unwrap();
    (d, session, src)
}

const LINE: &str = "{\"seq\":1}\n";

#[test]
fn a_compressed_day_file_is_named_by_its_stamp() {
    let (d, _, src) = day_file(LINE);
    let (lines, _g) = capture();
    compress_claimed(&src, &crate::compress::compress_file);
    let gz = src.with_extension("jsonl.gz");
    assert!(gz.exists());
    assert_named(&lines, d.path(), "compressed day file", &format!("{STAMP}/events-20261201.jsonl.gz"), &gz);
}

#[test]
fn a_day_file_in_use_is_named_by_its_stamp() {
    let (d, _, src) = day_file(LINE);
    let _held = claim(&src).unwrap().unwrap();
    let (lines, _g) = capture();
    compress_claimed(&src, &|_| unreachable!("the file is in use"));
    assert_named(&lines, d.path(), "the file is in use", &format!("{STAMP}/events-20261201.jsonl"), &src);
}

/// Hard case: the error text holds the path too.
#[test]
fn a_failed_compression_is_named_by_its_stamp_also_in_the_error() {
    let (d, _, src) = day_file(LINE);
    let (lines, _g) = capture();
    compress_claimed(&src, &|p| Err(io::Error::other(format!("cannot rename {}", p.display()))));
    assert_named(&lines, d.path(), "compression failed", &format!("{STAMP}/events-20261201.jsonl"), &src);
    let want = format!("cannot rename {STAMP}/events-20261201.jsonl");
    assert!(lines.visible().iter().any(|l| l.contains(&want)), "the cause stays in the line: {:?}", lines.visible());
}

#[test]
fn a_day_file_that_cannot_be_locked_is_named_by_its_stamp() {
    let (d, _, src) = day_file(LINE);
    let below = src.join("events-20261202.jsonl"); // below a file: the open fails with "not a directory"
    let (lines, _g) = capture();
    compress_claimed(&below, &|_| unreachable!("not locked"));
    assert_named(&lines, d.path(), "cannot lock day file", &format!("{STAMP}/<dir>/events-20261202.jsonl"), &below);
}

/// The lines of the crash recovery: a torn tail, a day file that is in its `.gz` already, and a
/// temporary file.
#[test]
fn the_recovery_lines_name_the_files_by_the_stamp() {
    let (d, session, src) = day_file(LINE);
    let gz = crate::compress::compress_file(&src).unwrap();
    fs::write(&src, format!("{LINE}{{\"seq\":2")).unwrap();
    let tmp = session.join("meta.json.tmp");
    fs::write(&tmp, "half").unwrap();
    let (lines, _g) = capture();
    recover_session(&session, chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()).unwrap();
    assert!(gz.exists() && !src.exists() && !tmp.exists());
    let day = format!("{STAMP}/events-20261201.jsonl");
    assert_named(&lines, d.path(), "truncated partial or invalid tail", &day, &src);
    assert_named(&lines, d.path(), "removing day file already in .gz", &day, &src);
    assert_named(&lines, d.path(), "removed leftover temp file", &format!("{STAMP}/meta.json.tmp"), &tmp);
}

fn prepare(data_dir: &Path) -> anyhow::Result<crate::Prepared> {
    crate::prepare(data_dir, &crate::synth::meta(SESSION, chrono::Utc::now()), &crate::SystemClock)
}

#[test]
fn an_opened_session_is_named_by_its_stamp() {
    let d = tempfile::tempdir().unwrap();
    let (lines, _g) = capture();
    prepare(d.path()).unwrap();
    assert_named(&lines, d.path(), "store: session opened", STAMP, &d.path().join(SESSION));
}

/// The caller of the open logs its error (review 0555 r1 f2).
#[test]
fn an_open_error_has_no_point_and_no_data_dir() {
    type Break = fn(&Path);
    let rows: [(&str, Break, &str); 5] = [
        ("data dir", |d| fs::write(d, "a file").unwrap(), "cannot create data dir <dir>: "),
        ("lock", |d| fs::create_dir_all(d.join(crate::LOCK_FILE)).unwrap(), "cannot open lock file .lock: "),
        (
            "in use",
            |d| {
                fs::create_dir(d).unwrap();
                std::mem::forget(crate::take_lock(d).unwrap());
            },
            "data dir <dir> is in use by another linkwatch instance (lock .lock is held)",
        ),
        (
            "session dir",
            |d| {
                fs::create_dir(d).unwrap();
                fs::write(d.join(SESSION), "a file").unwrap();
            },
            &format!("cannot create session dir {STAMP}: "),
        ),
        ("meta", |d| fs::create_dir_all(d.join(SESSION).join(crate::META_FILE)).unwrap(), &format!("cannot write {STAMP}/meta.json: ")),
    ];
    for (what, break_it, want) in rows {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("lw-kitchen");
        break_it(&data);
        let Err(e) = prepare(&data) else { panic!("{what}: the open worked") };
        let e = format!("{e:#}");
        assert!(e.starts_with(want), "{what}: {e}");
        assert_hidden(&e, d.path());
    }
}

/// Task 0563: a session name that is not valid. The error names the limit, not the name, which holds
/// the point. Rows: a point of 120 characters; a name that was not built here.
#[tokio::test]
async fn an_invalid_session_name_is_not_in_the_error() {
    let now = chrono::DateTime::from_timestamp(1_796_119_810, 0).unwrap();
    let long = super::build(now, Some(&"kitchen-".repeat(15)));
    for name in [long.as_str(), "kitchen/desk", ".kitchen"] {
        let d = tempfile::tempdir().unwrap();
        let meta = crate::synth::meta(name, now);
        let Err(e) = crate::open(d.path(), meta, &crate::Storage::default(), (), std::sync::Arc::new(|| false)).await else {
            panic!("{name}: the open worked")
        };
        let e = format!("{e:#}");
        assert!(e.contains("invalid session name") && e.contains("at most 128 characters"), "{e}");
        assert_hidden(&e, d.path());
    }
}

/// The line of targets that do not reach `meta.json`: the error holds the path of the file.
#[test]
fn a_meta_file_that_cannot_be_read_is_named_by_its_stamp() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let (tx, mut updates) = crate::meta::MetaUpdates::channel(d.path().join(SESSION));
    let target = serde_json::from_value(serde_json::json!({ "iface": "eth0", "role": "ethernet" })).unwrap();
    tx.send_modify(|f| f.targets = vec![target]);
    let (lines, _g) = capture();
    rt.block_on(updates.save());
    let shown = lines.visible();
    assert!(shown.iter().any(|l| l.contains(&format!("cannot read {STAMP}/meta.json"))), "{shown:?}");
    shown.iter().for_each(|l| assert_hidden(l, d.path()));
}
