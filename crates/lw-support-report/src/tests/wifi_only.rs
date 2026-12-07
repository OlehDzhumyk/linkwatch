//! A Wi-Fi outage blames Wi-Fi only when a cable was measured at that time and the gateway did
//! not answer over the radio (task 0298, Opus review 7 quality should-fix 4).

use super::*;

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

/// A healthy cable session from `t0` for 8 h, with the episodes `eps`.
fn cable(eps: Vec<Episode>) -> SessionResult {
    mk_session("c1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.9, 0, None, None)], eps)
}

/// A Wi-Fi-only session from `from_h` hours after `t0` for 8 h, with one outage of `state` at `at_h`.
fn wifi(from_h: i64, at_h: i64, state: PathState) -> SessionResult {
    let at = t0() + Duration::hours(at_h);
    let ep = mk_ep("wlo1", IfaceRole::Wifi, at, 30, state, Verdict::SinglePath, IncidentOrigin::Network, false);
    let mut s = mk_session("w1", "bedroom", None, 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(-60.0), None)], vec![ep]);
    s.report.from = Some(t0() + Duration::hours(from_h));
    s.report.to = Some(t0() + Duration::hours(from_h + 8));
    s
}

fn isp_pack(sessions: &[SessionResult]) -> SupportPack {
    let input = SupportInput { sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts::default())
}

/// The ISP pack calls the fault Wi-Fi-only: it says not to file a line ticket and names the landlord.
fn blames_wifi_only(pack: &SupportPack) -> bool {
    let r = &pack.readiness;
    assert_eq!(r.do_not_file_isp_line_ticket, r.suggested_audience == Some(SupportAudience::Landlord), "{r:?}");
    r.do_not_file_isp_line_ticket
}

#[test]
fn a_wifi_outage_with_no_cable_measured_at_that_time_is_not_a_wifi_only_fault() {
    // The cable drops alone at 7.5 h while the Wi-Fi session runs: the comparison has a local
    // outage. The Wi-Fi outage at 12 h comes after the cable session ended.
    let cable_drop = mk_ep(
        "eth0",
        IfaceRole::Ethernet,
        t0() + Duration::minutes(450),
        5,
        PathState::LanDown,
        Verdict::SinglePath,
        IncidentOrigin::Network,
        false,
    );
    let pack = isp_pack(&[cable(vec![cable_drop.clone()]), wifi(7, 12, PathState::LanDown)]);
    assert!(!blames_wifi_only(&pack), "no cable at 12 h: {:?}", pack.readiness);

    // Guard: the same Wi-Fi outage at 7.6 h, while the cable ran, is a Wi-Fi-only fault.
    let mut during = wifi(7, 7, PathState::LanDown);
    during.report.episodes[0].start = t0() + Duration::minutes(456);
    during.report.episodes[0].end = during.report.episodes[0].start + Duration::seconds(30);
    assert!(blames_wifi_only(&isp_pack(&[cable(vec![cable_drop]), during])));
}

#[test]
fn a_wifi_outage_that_the_gateway_places_beyond_the_radio_is_not_a_wifi_only_fault() {
    for state in [PathState::IspDown, PathState::WanDown, PathState::DnsDown] {
        let pack = isp_pack(&[cable(vec![]), wifi(0, 1, state)]);
        assert!(!blames_wifi_only(&pack), "{state:?}: the gateway answered over the radio: {:?}", pack.readiness);
    }
    // Guard: the gateway lost over the radio while the cable stayed up is a Wi-Fi-only fault.
    assert!(blames_wifi_only(&isp_pack(&[cable(vec![]), wifi(0, 1, PathState::LanDown)])));
}

#[test]
fn a_wifi_only_session_keeps_its_wording() {
    let pack = isp_pack(&[wifi(0, 1, PathState::LanDown)]);
    assert!(!blames_wifi_only(&pack), "{:?}", pack.readiness);
    assert!(pack.readiness.warning_codes.iter().any(|c| c == "warn_wifi_only_for_isp"), "{:?}", pack.readiness.warning_codes);
}
