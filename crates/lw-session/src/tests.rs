//! Loader tests on small hand-written session folders. Whole-report parity with
//! `linkwatch analyze` is covered by the golden tests (`analysis_tests::golden_tests`), which load
//! their fixtures through [`load`].

use super::*;
use std::io::Write;
use std::path::Path;

mod agreement;
mod dns_servers;
mod hop;
mod network_end;
mod own_traffic;
mod proptests;
mod router_mac;

const META: &str = r#"{"v":1,"session":"S1","started":"2026-01-15T10:00:00.000Z","host":"h1","version":"0","point":"R1","config":{}}"#;

fn line(seq: u64, sec: u32, kind: &str) -> String {
    format!(r#"{{"v":1,"run":"r","seq":{seq},"ts":"2026-01-15T10:00:{sec:02}.000Z","mono_ns":0,"type":"event",{kind}}}"#)
}

fn write_session(dir: &Path, events: &[String]) {
    std::fs::write(dir.join("meta.json"), META).unwrap();
    std::fs::write(dir.join("events-20260115.jsonl"), events.join("\n") + "\n").unwrap();
}

fn suspend(seq: u64) -> String {
    line(seq, seq as u32, r#""kind":"suspend_gap","secs":10.0"#)
}

#[test]
fn missing_directory_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    let err = load(&d.path().join("nope"), &LoadOpts::default()).unwrap_err();
    assert!(err.to_string().contains("session directory not found"), "{err}");
}

#[test]
fn id_and_label_come_from_meta() {
    let d = tempfile::tempdir().unwrap();
    write_session(d.path(), &[suspend(1)]);
    let r = load(d.path(), &LoadOpts::default()).unwrap();
    assert_eq!(r.id, "S1");
    assert_eq!(r.label, "R1");
    assert!(r.meta.is_some());
}

#[test]
fn id_falls_back_to_folder_name_without_meta() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("20260115T100000Z_x");
    std::fs::create_dir(&dir).unwrap();
    let r = load(&dir, &LoadOpts::default()).unwrap();
    assert_eq!(r.id, "20260115T100000Z_x");
    assert_eq!(r.label, "20260115T100000Z_x");
    assert!(r.meta.is_none());
}

#[test]
fn events_fill_gaps_and_clock_jumps() {
    let d = tempfile::tempdir().unwrap();
    write_session(
        d.path(),
        &[
            suspend(1),
            line(2, 2, r#""kind":"clock_jump","wall_delta_s":5.0,"mono_delta_s":1.0"#),
            line(3, 3, r#""kind":"start","version":"0","gap_s":60.0,"boot_id":"b""#),
        ],
    );
    let r = load(d.path(), &LoadOpts::default()).unwrap();
    assert_eq!(r.clock_jumps, 1);
    assert_eq!(r.gaps.len(), 2, "one suspend gap and one monitor gap: {:?}", r.gaps);
}

#[test]
fn malformed_lines_are_counted_in_monitor_gaps() {
    let d = tempfile::tempdir().unwrap();
    write_session(d.path(), &[suspend(1), "{not json".into(), suspend(3)]);
    let r = load(d.path(), &LoadOpts::default()).unwrap();
    assert!(r.report.monitor_gaps.iter().any(|g| g == "1 malformed lines skipped while reading"), "{:?}", r.report.monitor_gaps);
    // Task 0237: a line of a newer format version is not read (its fields can mean something
    // else) and is named apart from the malformed lines.
    let newer =
        line(4, 40, r#""kind":"suspend_gap","secs":10.0"#).replacen(r#""v":1"#, &format!(r#""v":{}"#, crate::model::SCHEMA_VERSION + 1), 1);
    write_session(d.path(), &[suspend(1), "{not json".into(), suspend(3), newer]);
    let r2 = load(d.path(), &LoadOpts::default()).unwrap();
    assert_eq!(r2.gaps, r.gaps, "the newer line adds no gap");
    assert!(r2.report.monitor_gaps.iter().any(|g| g == "1 malformed lines skipped while reading"), "{:?}", r2.report.monitor_gaps);
    let note = "1 lines of a newer session format skipped: a newer linkwatch reads them";
    assert!(r2.report.monitor_gaps.iter().any(|g| g == note), "{:?}", r2.report.monitor_gaps);
}

fn cut_opts(max: usize) -> LoadOpts {
    LoadOpts { max_lines: Some(max), ..Default::default() }
}

/// The time at which each suspend gap ended (they are one second apart, 10 s long).
fn gap_ends(r: &SessionResult) -> Vec<String> {
    r.gaps.iter().map(|g| g.1.format("%H:%M:%S").to_string()).collect()
}

#[test]
fn max_lines_keeps_the_newest_lines_and_says_so() {
    let d = tempfile::tempdir().unwrap();
    write_session(d.path(), &[suspend(1), suspend(2), suspend(3)]);
    let all = load(d.path(), &LoadOpts::default()).unwrap();
    assert_eq!(gap_ends(&all), ["10:00:01", "10:00:02", "10:00:03"]);
    let cut = load(d.path(), &cut_opts(2)).unwrap();
    assert_eq!(gap_ends(&cut), ["10:00:02", "10:00:03"], "the oldest line is left out, not the newest");
    let note = cut.report.findings_msg.iter().find(|m| m.code == "f_lines_cut").expect("a finding says that lines were left out");
    assert_eq!((note.args["stream"].as_str(), note.args["dropped"].as_str(), note.args["limit"].as_str()), ("events", "1", "2"));
    assert!(note.text.contains("starts at 2026-01-15 10:00 UTC"), "{}", note.text);
    assert!(cut.report.findings.contains(&note.text), "the plain findings list has it too");
    assert!(cut.report.monitor_gaps.contains(&note.text), "{:?}", cut.report.monitor_gaps);
    let exact = load(d.path(), &cut_opts(3)).unwrap();
    assert_eq!(gap_ends(&exact).len(), 3);
    assert!(exact.report.findings_msg.iter().all(|m| m.code != "f_lines_cut"), "no cut, no note");
}

#[test]
fn max_lines_cuts_inside_day_files_and_between_them() {
    let d = tempfile::tempdir().unwrap();
    write_session(d.path(), &[suspend(1), suspend(2), suspend(3)]);
    // A second day file with the next three lines (the loader orders them by the file name).
    let next: Vec<String> = (4..=6).map(suspend).collect();
    std::fs::write(d.path().join("events-20260116.jsonl"), next.join("\n") + "\n").unwrap();
    for (max, kept) in [(6, 6), (4, 4), (3, 3), (2, 2), (1, 1)] {
        let r = load(d.path(), &cut_opts(max)).unwrap();
        let want: Vec<String> = (7 - kept..=6).map(|s| format!("10:00:0{s}")).collect();
        assert_eq!(gap_ends(&r), want, "limit {max}");
    }
}

#[test]
fn a_live_session_has_no_line_limit() {
    let d = tempfile::tempdir().unwrap();
    write_session(d.path(), &[suspend(1), suspend(2), suspend(3)]);
    let mut live = LiveSession::open(d.path(), cut_opts(2)).unwrap();
    assert_eq!(live.refresh(), 3);
    assert_eq!(gap_ends(&live.report()), ["10:00:01", "10:00:02", "10:00:03"]);
    // New lines keep coming after the limit would have been reached.
    std::fs::OpenOptions::new()
        .append(true)
        .open(d.path().join("events-20260115.jsonl"))
        .unwrap()
        .write_all((suspend(4) + "\n").as_bytes())
        .unwrap();
    assert_eq!(live.refresh(), 1);
    assert_eq!(gap_ends(&live.report()).len(), 4);
}
