//! A host fault is never a network fault, and a session without a cable proves nothing about
//! the line (task 0349). Synthetic data only.

use super::*;

fn isp_pack(session: SessionResult) -> SupportPack {
    pack_of(&[session])
}

fn pack_of(sessions: &[SessionResult]) -> SupportPack {
    pack_in(SupportLang::En, sessions)
}

fn pack_in(lang: SupportLang, sessions: &[SessionResult]) -> SupportPack {
    let input = SupportInput { sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { audience: Audience::Isp, lang, ..Default::default() })
}

#[test]
fn a_session_with_only_host_incidents_asks_nobody_to_fix_the_network() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let ep = mk_ep("eth0", IfaceRole::Ethernet, t0, 30, PathState::IspDown, Verdict::LineProblem, IncidentOrigin::Observer, false);
    let eth = mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None);
    let pack = isp_pack(mk_session("o1", "kitchen", None, 8.0, vec![eth], vec![ep]));
    assert!(pack.asks.is_empty(), "{:?}", pack.asks);
    assert!(pack.incidents.is_empty(), "{:?}", pack.incidents);
    assert!(!pack.readiness.do_not_file_isp_line_ticket);
    let r = &pack.ruled_out;
    // No load incident, so no load line, but the flag still says that load is left out.
    assert!(r.observer_faults_excluded && r.load_incidents_excluded, "{r:?}");
    assert!(r.wired_ethernet_tested && r.ntp_clock_synced && r.host_continuous_uptime, "{r:?}");
    assert!(!r.wifi_power_save_off && !r.router_zero_reboots, "{r:?}");
    let host_line = crate::i18n::ro_observer_excluded(SupportLang::En, 1);
    assert!(pack.ruled_out.items.contains(&host_line), "{:?}", pack.ruled_out.items);
}

#[test]
fn a_wifi_only_session_is_not_ready_for_the_provider_and_rules_out_no_cable() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let ep = mk_ep("wlo1", IfaceRole::Wifi, t0, 30, PathState::LanDown, Verdict::WifiProblem, IncidentOrigin::Network, false);
    let wifi = mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(-60.0), Some(5.0));
    let pack = isp_pack(mk_session("w1", "kitchen", None, 8.0, vec![wifi], vec![ep]));
    assert_eq!(pack.readiness.level, ReadinessLevel::Low);
    assert_eq!(pack.readiness.warning_codes, ["warn_wifi_only_for_isp"]);
    // Without a cable nothing shows that the fault is only on Wi-Fi: no redirect to the landlord.
    assert!(!pack.readiness.do_not_file_isp_line_ticket);
    assert!(!pack.ruled_out.wired_ethernet_tested);
}

#[test]
fn a_pack_with_no_session_rules_nothing_out() {
    let input = SupportInput { sessions: &[], site: None, router_audit: None, cve: None, router_log: &[] };
    let r = build_pack(&input, &SupportOpts::default()).ruled_out;
    let flags = [
        r.wired_ethernet_tested,
        r.ntp_clock_synced,
        r.wifi_power_save_off,
        r.router_zero_reboots,
        r.observer_faults_excluded,
        r.load_incidents_excluded,
        r.host_continuous_uptime,
    ];
    assert_eq!(flags, [false; 7]);
}

/// Task 0548: an unknown NTP state is said to be unknown. Only a reading "not synchronised" says
/// that the clock was wrong, and only a proved clock is ruled out.
#[test]
fn an_unknown_clock_is_not_an_unsynchronised_clock() {
    const SYNCED: &str = "NTP-synchronised UTC";
    const UNKNOWN: &str = "NTP state unknown on at least one host";
    const UNSYNCED: &str = "NTP unsynchronised on at least one host";
    const YES: Option<bool> = Some(true);
    const NO: Option<bool> = Some(false);
    const UNREAD: Option<bool> = None;
    /// Case, clock of each session, note `o_ntp` in the last one, method line, warning.
    type Row = (&'static str, &'static [Option<bool>], bool, &'static str, Option<&'static str>);
    let rows: [Row; 9] = [
        ("known true", &[YES], false, SYNCED, None),
        ("known false", &[NO], false, UNSYNCED, Some("warn_ntp_unsynced")),
        ("unknown", &[UNREAD], false, UNKNOWN, Some("warn_ntp_unknown")),
        ("a note of a bad part", &[YES], true, UNSYNCED, Some("warn_ntp_unsynced")),
        ("true and true", &[YES, YES], false, SYNCED, None),
        ("true and unknown", &[YES, UNREAD], false, UNKNOWN, Some("warn_ntp_unknown")),
        ("unknown and true", &[UNREAD, YES], false, UNKNOWN, Some("warn_ntp_unknown")),
        ("false and unknown", &[NO, UNREAD], false, UNSYNCED, Some("warn_ntp_unsynced")),
        ("unknown and false", &[UNREAD, NO], false, UNSYNCED, Some("warn_ntp_unsynced")),
    ];
    for (case, clocks, noted, method, warning) in rows {
        let mut sessions: Vec<_> = clocks.iter().map(|c| SessionResult { clock_synced: *c, ..cable_session(1.0) }).collect();
        if noted {
            sessions.last_mut().unwrap().report.observer_findings_msg.push(crate::model::msg!("o_ntp", "clock"));
        }
        let pack = pack_of(&sessions);
        assert!(pack.methodology.iter().any(|l| l.contains(method)), "{case}: {:?}", pack.methodology);
        let codes: Vec<&str> = pack.readiness.warning_codes.iter().map(String::as_str).filter(|c| c.starts_with("warn_ntp")).collect();
        assert_eq!(codes, Vec::from_iter(warning), "{case}");
        assert_eq!(pack.ruled_out.ntp_clock_synced, warning.is_none(), "{case}");
        assert_eq!(pack.readiness.level == ReadinessLevel::Low, warning == Some("warn_ntp_unsynced"), "{case}: {:?}", pack.readiness);
    }
}

/// Tasks 0548, 0599: the method line names the smallest tick of the sessions, in any order. It does
/// not claim it for all of them when one had a longer tick.
#[test]
fn the_method_line_has_the_smallest_tick_of_the_sessions() {
    let idle = |tick_s| {
        let mut s = cable_session(tick_s);
        s.report.ifaces.clear();
        s
    };
    // (case, sessions, the tick, a session was slower)
    let rows = [
        ("1 s, then 5 s", vec![cable_session(1.0), cable_session(5.0)], "1.0", true),
        ("5 s, then 1 s", vec![cable_session(5.0), cable_session(1.0)], "1.0", true),
        ("5 s only", vec![cable_session(5.0)], "5.0", false),
        ("1 s twice", vec![cable_session(1.0), cable_session(1.0)], "1.0", false),
        ("a session without a tick", vec![cable_session(5.0), cable_session(0.0)], "5.0", false),
        ("a session that measured nothing", vec![cable_session(5.0), idle(1.0)], "5.0", false),
        ("nothing measured", vec![idle(5.0)], "5.0", false),
    ];
    for (case, sessions, tick, slower) in rows {
        let (en, uk) = if slower {
            (format!("probes every {tick} s or slower with"), format!("кожні {tick} с або рідше:"))
        } else {
            (format!("Continuous {tick}s direct"), format!("кожні {tick} с:"))
        };
        for (lang, want) in [(SupportLang::En, en), (SupportLang::Uk, uk)] {
            let line = pack_in(lang, &sessions).methodology.remove(0);
            assert!(line.contains(&want), "{case}: {line}");
        }
    }
}

fn cable_session(tick_s: f64) -> SessionResult {
    let mut s = mk_session("c1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None)], vec![]);
    s.report.tick_s = tick_s;
    s
}
