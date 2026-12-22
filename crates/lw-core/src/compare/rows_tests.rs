use super::*;
use crate::analyze::Report;
use crate::compare::{CompareOpts, compare};
use crate::model::IfaceRole;
use chrono::{DateTime, Duration};

fn path(name: &str, role: IfaceRole, ticks: u64, pct: f64) -> IfaceReport {
    IfaceReport { iface: name.into(), role: Some(role), ticks, availability_pct: pct, ..Default::default() }
}

/// A session of one hour that starts `at_h` hours after a fixed time.
fn session(id: &str, at_h: i64, ifaces: Vec<IfaceReport>) -> SessionResult {
    let from = DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::hours(at_h);
    let report = Report { from: Some(from), to: Some(from + Duration::hours(1)), hours: 1.0, ifaces, ..Default::default() };
    SessionResult {
        id: id.into(),
        label: id.into(),
        meta: None,
        network: Default::default(),
        clock_synced: Some(true),
        clock_jumps: 0,
        gaps: vec![],
        report,
    }
}

/// Task 0295 (from 0296): the row of a session is the same alone (a pack of one session) and in a
/// comparison: the path with the lowest availability, never a healthier Wi-Fi path beside it. On a tie it is
/// the Wi-Fi path.
#[test]
fn a_session_has_the_same_row_alone_and_in_a_comparison() {
    use IfaceRole::{Ethernet, Wifi};
    let rows = [
        ("the cable failed", vec![path("eth0", Ethernet, 3600, 97.0), path("wlo1", Wifi, 3600, 99.9)], ("eth0", 97.0, true)),
        ("the Wi-Fi failed", vec![path("eth0", Ethernet, 3600, 99.9), path("wlo1", Wifi, 3600, 97.0)], ("wlo1", 97.0, true)),
        ("a tie", vec![path("eth0", Ethernet, 3600, 100.0), path("wlo1", Wifi, 3600, 100.0)], ("wlo1", 100.0, true)),
        ("the Wi-Fi never measured", vec![path("wlo1", Wifi, 0, 0.0), path("eth0", Ethernet, 3600, 99.0)], ("eth0", 99.0, true)),
        ("nothing measured", vec![path("wlo1", Wifi, 0, 0.0), path("eth0", Ethernet, 0, 0.0)], ("wlo1", 0.0, false)),
    ];
    for (name, ifaces, want) in rows {
        let s = session("a", 0, ifaces);
        let alone = SessionRow::of(&s);
        assert_eq!((alone.iface.as_str(), alone.availability_pct, alone.measured), want, "{name}");
        let other = session("b", 0, vec![path("eth0", Ethernet, 3600, 100.0)]);
        let cmp = compare(vec![s, other], &CompareOpts::default());
        assert_eq!(serde_json::to_value(&cmp.sessions[0]).unwrap(), serde_json::to_value(&alone).unwrap(), "{name}");
    }
}

/// The signal and the retry rate of a row come from the measured Wi-Fi path, also when the row
/// shows the cable; of two Wi-Fi paths, the lowest one.
#[test]
fn a_row_has_the_radio_numbers_of_the_measured_wifi_path() {
    use IfaceRole::{Ethernet, Wifi};
    let eth = |pct| IfaceReport { net_rtt_med: Some(7.0), speed_med_mbps: Some(300.0), ..path("eth0", Ethernet, 3600, pct) };
    let wifi = |name, ticks, pct, dbm: f64| IfaceReport {
        signal_med: Some(dbm),
        retry_rate_per_min: Some(-dbm),
        net_rtt_med: Some(20.0),
        ..path(name, Wifi, ticks, pct)
    };
    // (case, paths, the path of the row, its internet RTT, signal)
    let rows = [
        ("tie at 100 %", vec![eth(100.0), wifi("wlo1", 3600, 100.0, -80.0)], "wlo1", 20.0, Some(-80.0)),
        ("the cable is lower", vec![eth(99.9), wifi("wlo1", 3600, 100.0, -80.0)], "eth0", 7.0, Some(-80.0)),
        ("two Wi-Fi paths", vec![eth(90.0), wifi("wlo1", 3600, 100.0, -50.0), wifi("wlo2", 3600, 99.0, -80.0)], "eth0", 7.0, Some(-80.0)),
        ("the Wi-Fi never measured", vec![eth(100.0), wifi("wlo1", 0, 0.0, -80.0)], "eth0", 7.0, None),
    ];
    for (name, ifaces, iface, rtt, dbm) in rows {
        let row = SessionRow::of(&session("a", 0, ifaces));
        assert_eq!((row.iface.as_str(), row.net_rtt_med), (iface, Some(rtt)), "{name}");
        assert_eq!((row.signal_med, row.retry_rate_per_min), (dbm, dbm.map(|d: f64| -d)), "{name}");
        let poor = Some(crate::pack_rules::PointStatus::Poor);
        assert_eq!(crate::pack_rules::point_status(&row) == poor, dbm.is_some(), "{name}: a weak signal is Poor");
    }
}

/// The before/after check reads measured rows only: a session with no tick has 0 % that nobody
/// measured, so it is neither "before" nor "after".
#[test]
fn a_before_after_check_never_reads_a_row_that_measured_nothing() {
    let row = |id: &str, at_h, ticks| {
        let s = session(id, at_h, vec![path("wlo1", IfaceRole::Wifi, ticks, if ticks > 0 { 99.0 } else { 0.0 })]);
        SessionRow { point: Some("kitchen".into()), ..SessionRow::of(&s) }
    };
    let ids = |rows: &[SessionRow]| before_after(rows).iter().map(|&(a, b)| (rows[a].id.clone(), rows[b].id.clone())).collect::<Vec<_>>();
    assert_eq!(ids(&[row("late", 9, 3600), row("early", 0, 3600)]), [("early".to_string(), "late".to_string())]);
    assert_eq!(ids(&[row("empty", 0, 0), row("late", 9, 3600)]), []);
    assert_eq!(ids(&[row("empty", 0, 0), row("mid", 3, 3600), row("late", 9, 3600)]), [("mid".to_string(), "late".to_string())]);
    assert_eq!(ids(&[row("one", 0, 3600), row("same time", 0, 3600)]), [], "they overlap");
}
