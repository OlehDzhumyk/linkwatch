//! Task 0541 item 5 (audit Opus 6, 7; neon f2c): a failed speed test is no speed, and the
//! evening speed finding needs enough evening tests on enough days, on a wired path.

use super::*;
use chrono::TimeZone;

/// A session of `days` days with one sample per path per hour and the speed tests `tests`:
/// (path, day, local hour, Mbit/s, error).
fn session(tests: &[(&str, i64, u32, f64, Option<&str>)]) -> Report {
    let day0 = Utc.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for h in 0..24 * 8 {
        let t = day0 + Duration::hours(h);
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, PathState::Ok, 3.0)));
    }
    for &(iface, day, hour, mbps, err) in tests {
        let t = day0 + Duration::days(day) + Duration::hours(i64::from(hour)) + Duration::minutes(30);
        let r = SpeedResult { iface: iface.into(), bytes: 1, secs: 8.0, mbps: Some(mbps), err: err.map(Into::into), ..Default::default() };
        a.push(&env(t, Record::Speed(r)));
    }
    a.finish(&[])
}

fn evening_finding(r: &Report) -> bool {
    r.findings_msg.iter().any(|m| m.code == "f_evening_speed")
}

/// Seven daytime tests at 100 Mbit/s on `iface`, and the evening tests `evenings` (day, Mbit/s).
fn week(iface: &'static str, evenings: &[(i64, f64)]) -> Vec<(&'static str, i64, u32, f64, Option<&'static str>)> {
    let mut v: Vec<_> = (0..7).map(|d| (iface, d, 11, 100.0, None)).collect();
    v.extend(evenings.iter().map(|&(d, m)| (iface, d, 20, m, None)));
    v
}

#[test]
fn one_evening_sample_gives_no_evening_finding() {
    // (case, tests, evening finding)
    let rows: Vec<(&str, Vec<_>, bool)> = vec![
        ("7 daily tests and one low evening test", week("eth0", &[(3, 55.0)]), false),
        ("3 low evening tests (below 4)", week("eth0", &[(1, 55.0), (2, 55.0), (3, 55.0)]), false),
        ("4 low evening tests on 2 days (below 3 days)", week("eth0", &[(1, 55.0), (1, 50.0), (2, 55.0), (2, 50.0)]), false),
        ("Wi-Fi: 4 low evening tests on 4 days", week("wlo1", &[(1, 55.0), (2, 55.0), (3, 55.0), (4, 55.0)]), false),
        ("control: cable, 4 low evening tests on 4 days", week("eth0", &[(1, 55.0), (2, 55.0), (3, 55.0), (4, 55.0)]), true),
    ];
    for (case, tests, want) in rows {
        assert_eq!(evening_finding(&session(&tests)), want, "{case}");
    }
}

#[test]
fn a_failed_speed_test_is_not_in_the_median() {
    let mut tests = week("eth0", &[]);
    // Nine partial tests (more than the good ones) that ended with an error: their rate is no line speed.
    tests.extend((0..9).map(|d| ("eth0", d % 7, 12, 16.0, Some("recv_failed"))));
    let r = session(&tests);
    let eth = r.ifaces.iter().find(|i| i.iface == "eth0").expect("eth0");
    assert_eq!(eth.speed_med_mbps, Some(100.0), "{eth:#?}");
    assert_eq!(eth.speed_tests, 7, "only the tests that gave a speed count");
}

/// Task 0200: the Markdown report names the median speed and the number of its tests.
#[test]
fn the_markdown_report_has_the_median_speed_and_the_test_count_of_each_path() {
    let day = |iface, h, mbps, err| (iface, 0, h, mbps, err);
    let failed = Some("recv_failed");
    // (case, tests, the speed lines of the report)
    let rows: Vec<(&str, Vec<_>, Vec<&str>)> = vec![
        (
            "3 tests",
            vec![day("eth0", 9, 100.0, None), day("eth0", 10, 120.0, None), day("eth0", 11, 110.0, None)],
            vec!["- eth0: download speed 110.0 Mbit/s (median of 3 speed tests)"],
        ),
        ("1 test", vec![day("wlo1", 9, 87.65, None)], vec!["- wlo1: download speed 87.7 Mbit/s (one speed test)"]),
        ("no test", vec![], vec![]),
        ("failed tests only", vec![day("eth0", 9, 16.0, failed), day("eth0", 10, 16.0, failed)], vec![]),
        (
            "2 paths, one failed test",
            vec![day("eth0", 9, 100.0, None), day("eth0", 10, 16.0, failed), day("wlo1", 9, 50.0, None)],
            vec!["- eth0: download speed 100.0 Mbit/s (one speed test)", "- wlo1: download speed 50.0 Mbit/s (one speed test)"],
        ),
    ];
    for (case, tests, want) in rows {
        let r = session(&tests);
        let md = to_markdown(&r);
        let got: Vec<&str> = md.lines().filter(|l| l.contains("download speed")).collect();
        assert_eq!(got, want, "{case}");
    }
}

/// A path that never measured shows the median of its tests, but no evening finding: it has no
/// availability to read it beside.
#[test]
fn an_unmeasured_path_has_a_speed_line_and_no_evening_finding() {
    let slow_evening = |ticks| {
        let i = IfaceReport {
            iface: "eth0".into(),
            role: Some(IfaceRole::Ethernet),
            ticks,
            speed_med_mbps: Some(100.0),
            speed_peak_med_mbps: Some(20.0),
            speed_tests: 11,
            ..Default::default()
        };
        let found = super::super::detect::findings(&Report { ifaces: vec![i], ..Default::default() });
        ["f_speed", "f_evening_speed"].map(|c| found.iter().any(|m| m.code == c))
    };
    assert_eq!(slow_evening(0), [true, false], "never measured");
    assert_eq!(slow_evening(3600), [true, true], "measured");
}
