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

/// Task 0560: a start error goes to the journal, and a point names a place in the home. The error
/// names the setting with the wrong point, not its value. Rows: the config; `--point`; `--point`
/// over a good point of the config.
#[tokio::test]
async fn a_point_that_the_site_file_does_not_have_is_named_by_its_setting() {
    const SITE: &str = r#"
[[unit_type]]
id = "flat"
width_m = 10.0
depth_m = 8.0
rooms = [{ id = "R1", rect = [0, 0, 4, 4] }]

[[building]]
id = "B1"
units = [{ id = "F1", type = "flat", floor = 0 }]
"#;
    let wrong = "lw-attic/anna";
    let d = tempfile::tempdir().unwrap();
    let site = d.path().join("site.toml");
    std::fs::write(&site, SITE).unwrap();
    for (flag, config, setting) in [
        (None, Some(wrong), "`point` of `[site]` in the config"),
        (Some(wrong), None, "--point"),
        (Some(wrong), Some("B1/F1/R1"), "--point"),
    ] {
        let mut cfg = test_config(d.path());
        (cfg.site.file, cfg.site.point) = (Some(site.clone()), config.map(Into::into));
        let opts = RunOpts { point: flag.map(Into::into), ..Default::default() };
        let (_stop, stop_rx) = mpsc::channel(1);
        let (lines, _g) = capture();
        let run = run_with(cfg, opts, Live::new(), crate::control::channel(), stop_rx, None);
        let e = format!("{:#}", run.await.unwrap_err());
        assert!(e.contains(setting) && e.contains("is not defined in the site file"), "{setting}: {e}");
        for text in lines.visible().iter().chain([&e]) {
            assert!(!text.contains("attic") && !text.contains("anna"), "{setting}: {text}");
        }
    }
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
