//! What `check` prints for a broken site file (task 0446): `next_start` loads it, and its log line
//! goes to the output of `check`.

use super::*;
use crate::log::capture::{Lines, capture};

/// The text of every ERROR line.
fn errors(lines: &Lines) -> Vec<String> {
    lines.lines().into_iter().filter(|(l, _)| *l == tracing::Level::ERROR).map(|(_, t)| t).collect()
}

#[test]
fn a_broken_site_file_gives_one_error_line_that_names_it_once() {
    let d = tempfile::tempdir().unwrap();
    let site = d.path().join("site.toml");
    std::fs::write(&site, "not a site [").unwrap();
    let mut cfg = test_config(d.path());
    cfg.site.file = Some(site.clone());
    // One stored session, so that `next_start` asks the start rule and loads the site.
    let stored = d.path().join("20261208T010203Z");
    std::fs::create_dir(&stored).unwrap();
    let meta = serde_json::json!({"v": SCHEMA_VERSION, "session": "20261208T010203Z", "started": "2026-12-08T01:02:03Z",
        "host": "h", "version": "0.13.0", "config": {}});
    std::fs::write(stored.join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();

    let (captured, _g) = capture();
    next_start(&cfg, &[]);
    let lines = errors(&captured);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].matches(site.to_str().unwrap()).count(), 1, "{}", lines[0]);
}

/// Task 0469: another test thread can call a log line first (a test without a capture). The
/// capture must still get that line when its own thread calls it.
#[test]
fn a_line_called_first_by_another_thread_is_captured() {
    fn line() {
        tracing::error!("first called by another thread");
    }
    let (captured, _g) = capture();
    std::thread::spawn(line).join().unwrap();
    line();
    let lines = errors(&captured);
    assert_eq!(lines.len(), 1, "the line is missing: {lines:?}");
}
