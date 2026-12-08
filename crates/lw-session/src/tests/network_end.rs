//! Task 0442: a session that a network change ended says so, with the path and the time.

use super::*;

/// A session in the time zone UTC+02:00, so the line must show session time, not UTC.
const META_PLUS_2: &str =
    r#"{"v":1,"session":"S1","started":"2026-01-15T10:00:00.000Z","host":"h1","version":"0","config":{},"tz_offset_s":7200}"#;
const CHANGE: &str = r#""kind":"network_change","iface":"wlo1","step":"ssid""#;
const SPLIT: &str = r#""kind":"stop","reason":"network_changed""#;
const TEST_STOP: &str = r#""kind":"stop","reason":"test""#;
const START: &str = r#""kind":"start","version":"0","boot_id":"b""#;
const LINE: &str = "The session ended: path wlo1 joined another network at 2026-01-15 12:00 UTC+02:00.";

#[test]
fn a_network_change_ends_the_report_with_the_path_and_the_time() {
    let rows: [(&str, &[&str], bool); 5] = [
        ("ended by the change", &[START, CHANGE, SPLIT], true),
        ("another stop reason", &[START, TEST_STOP], false),
        ("a change, then another stop reason", &[START, CHANGE, TEST_STOP], false),
        ("the run died before its stop", &[START, CHANGE], false),
        ("the session was continued later", &[START, CHANGE, SPLIT, START], false),
    ];
    for (case, kinds, said) in rows {
        let d = tempfile::tempdir().unwrap();
        let events: Vec<String> = (1..).zip(kinds).map(|(n, kind)| line(n, n as u32, kind)).collect();
        write_session(d.path(), &events);
        std::fs::write(d.path().join("meta.json"), META_PLUS_2).unwrap();
        let report = load(d.path(), &LoadOpts::default()).unwrap().report;
        let found: Vec<&str> = report.findings_msg.iter().filter(|m| m.code == "f_network_changed").map(|m| m.text.as_str()).collect();
        let want: &[&str] = if said { &[LINE] } else { &[] };
        assert_eq!(found, want, "{case}");
        assert_eq!(report.findings.iter().any(|f| f == LINE), said, "{case}: the plain findings");
        assert_eq!(crate::analyze::to_markdown(&report).contains("joined another network"), said, "{case}: Markdown");
    }
}
