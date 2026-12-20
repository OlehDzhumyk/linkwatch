//! Task 0541 item 4 (audit Opus 2): the router uptime that the analyzer reads (UPnP `NewUptime`)
//! is the uptime of the WAN connection, not of the router. A reset is a WAN reconnect (a PPPoE
//! redial, a DHCP renew of the ISP), not a router reboot: the text names the WAN, and the result is
//! not High on this hint alone.

use super::*;

#[test]
fn a_wan_uptime_reset_is_not_a_router_reboot() {
    let router = |up| Record::Router(RouterSample { uptime_s: Some(up), ..Default::default() });
    // (case, state of the Wi-Fi drop); Ethernet stays fine, so nothing else gives High.
    for (case, bad) in [("with a gateway loss", PathState::LanDown), ("without a gateway loss", PathState::WanDown)] {
        let r = run(100..130, 0..0, bad, vec![(50, router(86_400)), (120, router(5))]);
        let f = &ep(&r, "wlo1").finding;
        let texts: Vec<&str> = f.evidence.iter().map(|e| e.msg.text.as_str()).collect();
        assert!(texts.iter().any(|t| t.contains("WAN") && t.contains("reconnected")), "{case}: names the WAN reconnect: {texts:?}");
        assert!(!texts.iter().any(|t| t.contains("reboot")), "{case}: no router reboot: {texts:?}");
        assert_eq!(f.network_causes.first(), Some(&NetworkCause::RouterReboot), "{case}: the cause key stays: {f:#?}");
        assert_eq!(f.confidence, Confidence::Medium, "{case}: a WAN reconnect alone is no High: {f:#?}");
    }
}
