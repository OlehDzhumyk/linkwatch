//! The session's time zone (`SessionMeta::tz_offset_s`) sets every local hour of the report; the
//! time zone of the host that runs the analysis does not.
use super::*;

/// UTC+03:00: no host in CI or on a developer machine is likely to use it, and an hour that
/// falls in the evening there (16:00 UTC = 19:00) is not evening in UTC.
fn plus3() -> FixedOffset {
    FixedOffset::east_opt(3 * 3600).unwrap()
}

fn meta(tz_offset_s: Option<i32>) -> SessionMeta {
    SessionMeta {
        v: 1,
        session: "s".into(),
        started: DateTime::from_timestamp(0, 0).unwrap(),
        host: "h".into(),
        version: "0".into(),
        point: None,
        label: None,
        note: None,
        config: serde_json::json!({}),
        host_id: None,
        tz_offset_s,
        clock_synced: None,
        network: None,
        targets: Vec::new(),
        signals: None,
        adapters: Vec::new(),
    }
}

#[test]
fn the_session_offset_comes_from_meta_and_defaults_to_utc() {
    assert_eq!(Opts::for_session(Some(&meta(Some(3 * 3600)))).tz, plus3());
    assert_eq!(Opts::for_session(Some(&meta(None))).tz.local_minus_utc(), 0);
    assert_eq!(Opts::for_session(None).tz.local_minus_utc(), 0);
    // Out of range (more than a day): UTC, not a panic.
    assert_eq!(Opts::for_session(Some(&meta(Some(90_000)))).tz.local_minus_utc(), 0);
}

/// Six 30 s outages a day at 16:xx UTC, on four days: in UTC+3 they are evening outages at 19:xx.
fn evening_outages(tz: FixedOffset) -> Report {
    let mut a = Analyzer::new(Opts { tz, ..Opts::default() });
    let day0 = Utc.with_ymd_and_hms(2026, 3, 2, 16, 0, 0).unwrap();
    for day in 0..4 {
        for k in 0..2 {
            let t0 = day0 + Duration::days(day) + Duration::minutes(20 * k);
            for i in 0..120 {
                let st = if (30..60).contains(&i) { PathState::LanDown } else { PathState::Ok };
                a.push(&env(t0 + Duration::seconds(i), samp("eth0", IfaceRole::Ethernet, st, 1.0)));
            }
        }
    }
    a.finish(&[])
}

#[test]
fn hour_rows_patterns_and_notes_use_the_session_offset() {
    let r = evening_outages(plus3());
    let hours: Vec<u32> = r.ifaces[0].hours.iter().map(|h| h.hour).collect();
    assert_eq!(hours, vec![19], "hour rows are in the session's local time");
    assert_eq!(r.ifaces[0].hours[0].episodes, 8);
    let codes: Vec<&str> = r.patterns_msg.iter().map(|m| m.code.as_str()).collect();
    assert!(codes.contains(&"pt_evening"), "19:xx local is evening: {codes:?}");
    let hour = r.patterns_msg.iter().find(|m| m.code == "pt_hour").expect("hour pattern");
    assert_eq!(hour.args.get("h").map(String::as_str), Some("19"));
    assert_eq!(r.tz_offset_s, 3 * 3600);
    let md = to_markdown(&r);
    assert!(md.contains("2026-03-02 19:00:00"), "Markdown period in local time:\n{md}");

    // The same data in UTC: 16:xx, not evening.
    let u = evening_outages(utc());
    assert_eq!(u.ifaces[0].hours.iter().map(|h| h.hour).collect::<Vec<_>>(), vec![16]);
    assert!(!u.patterns_msg.iter().any(|m| m.code == "pt_evening"), "{:?}", u.patterns_msg);
}

#[test]
fn the_period_header_names_the_zone_of_its_times() {
    let period = |tz| {
        let md = to_markdown(&evening_outages(tz));
        md.lines().find(|l| l.starts_with("Period:")).expect("period line").to_string()
    };
    let (plus, utc) = (period(plus3()), period(utc()));
    assert!(plus.contains("times in UTC+03:00)"), "{plus}");
    assert!(utc.contains("times in UTC)"), "an unknown offset is UTC, and says so: {utc}");
    assert!(!plus.contains("local time") && !utc.contains("local time"));
    assert!(period(FixedOffset::west_opt(5 * 3600 + 1800).unwrap()).contains("times in UTC-05:30)"));
}

#[test]
fn router_log_times_are_read_at_the_session_offset() {
    let lines = parse_router_log("03/02/2026 19:30:00 Critical SYNC Timing Synchronization failure", plus3());
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].ts, Utc.with_ymd_and_hms(2026, 3, 2, 16, 30, 0).unwrap());
    let lines = parse_router_log("03/02/2026 19:30:00 Critical SYNC Timing Synchronization failure", utc());
    assert_eq!(lines[0].ts, Utc.with_ymd_and_hms(2026, 3, 2, 19, 30, 0).unwrap());
}
