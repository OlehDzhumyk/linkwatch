//! Task 0552 (review 0546 r1 f1): the line of a session whose evidence index cannot be read names
//! the session by its time stamp. The directory name ends with the point, a place in the home, and
//! the full path holds the data dir. Names are invented.

use super::*;

#[path = "../../../lw-run/src/log/capture.rs"]
pub(super) mod capture;

/// Hard cases: a point with `_` and `-`; the path of a session directory.
#[test]
fn an_unreadable_index_line_has_the_session_time_stamp_and_no_point() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("20261201T101010Z_kitchen_wifi-2");
    // A directory where the index file should be: reading it fails with an error that is not "missing".
    std::fs::create_dir_all(dir.join("evidence").join("index.json")).unwrap();
    let (lines, _g) = capture::capture();
    let views = PackViews::load(std::slice::from_ref(&dir), |_| true);
    assert!(views.views().is_empty());
    let shown = lines.visible();
    let line: Vec<_> = shown.iter().filter(|l| l.contains("evidence index not readable")).collect();
    assert_eq!(line.len(), 1, "{shown:?}");
    assert!(line[0].contains("20261201T101010Z"), "{line:?}");
    for l in &shown {
        let path = d.path().to_string_lossy();
        assert!(!l.contains("kitchen") && !l.contains(path.as_ref()), "a point or a path in a journal line: {l}");
    }
}

pub(super) const SESSION: &str = "20261201T101010Z_kitchen-wifi-2";
const STAMP: &str = "20261201T101010Z-2";

/// One visible line holds `message` and the stamp; no visible line holds the point or the data dir.
pub(super) fn assert_stamp_only(lines: &capture::Lines, data_dir: &Path, message: &str) {
    let shown = lines.visible();
    let named: Vec<_> = shown.iter().filter(|l| l.contains(message)).collect();
    assert_eq!(named.len(), 1, "{message}: {shown:?}");
    assert!(named[0].contains(STAMP), "{named:?}");
    let data_dir = data_dir.to_string_lossy();
    for l in &shown {
        assert!(!l.contains("kitchen") && !l.contains(data_dir.as_ref()), "a point or a path in a journal line: {l}");
    }
}

/// A session directory with `n` event lines and no `meta.json`: its id is the directory name.
fn session_with_events(data_dir: &Path, n: usize) -> (PathBuf, PathBuf) {
    let dir = data_dir.join(SESSION);
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("events-20261201.jsonl");
    std::fs::write(&file, events(n)).unwrap();
    (dir, file)
}

fn events(n: usize) -> String {
    (0..n)
        .map(|i| {
            let ts = format!("2026-12-01T10:10:{i:02}.000Z");
            format!(r#"{{"v":1,"run":"r","seq":{i},"ts":"{ts}","mono_ns":0,"type":"event","kind":"suspend_gap","secs":10.0}}"#) + "\n"
        })
        .collect()
}

/// Task 0555 (review 0552 r1 f8): the line of a stream that is cut at the line limit.
#[test]
fn a_cut_stream_line_has_the_session_time_stamp_and_no_point() {
    let d = tempfile::tempdir().unwrap();
    let (dir, _) = session_with_events(d.path(), 3);
    let (lines, _g) = capture::capture();
    crate::load(&dir, &crate::LoadOpts { max_lines: Some(2), ..Default::default() }).unwrap();
    assert_stamp_only(&lines, d.path(), "is longer than 2 lines");
}

/// Task 0555 (review 0552 r1 f8): the line of a live session whose file got shorter.
#[test]
fn a_shrunk_file_line_has_the_session_time_stamp_and_no_point() {
    let d = tempfile::tempdir().unwrap();
    let (dir, file) = session_with_events(d.path(), 3);
    let mut live = crate::LiveSession::open(&dir, crate::LoadOpts::default()).unwrap();
    assert_eq!(live.refresh(), 3);
    std::fs::write(&file, events(1)).unwrap();
    let (lines, _g) = capture::capture();
    live.refresh();
    assert_stamp_only(&lines, d.path(), "a file got shorter");
}

/// Review 0555 r1 f3: the web logs the error of a session directory that went away.
#[test]
fn the_error_of_a_missing_session_directory_has_the_stamp_and_no_path() {
    let d = tempfile::tempdir().unwrap();
    for (name, want) in [(SESSION, STAMP), ("kitchen", "<dir>")] {
        let e = crate::load(&d.path().join(name), &crate::LoadOpts::default()).unwrap_err();
        assert_eq!(format!("{e:#}"), format!("session directory not found: {want}"));
    }
}
