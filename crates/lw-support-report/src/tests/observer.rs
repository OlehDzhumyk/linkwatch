//! A host fault is never a network fault, and a session without a cable proves nothing about
//! the line (task 0349). Synthetic data only.

use super::*;

fn isp_pack(session: SessionResult) -> SupportPack {
    let sessions = [session];
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { audience: SupportAudience::Isp, lang: SupportLang::En, ..Default::default() })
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
