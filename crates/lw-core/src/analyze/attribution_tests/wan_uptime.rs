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

/// Task 0544 (review 0541 f5): on a single path nothing else compares, so the WAN reset alone
/// lifts the attribution from Low to Medium (`network.rs`, `|| f.router_reboot_near`).
#[test]
fn a_wan_uptime_reset_on_a_single_path_gives_medium() {
    // (case, reset in the episode, expected confidence)
    for (case, reset, want) in [("WAN reset", true, Confidence::Medium), ("no reset", false, Confidence::Low)] {
        let mut a = Analyzer::new(Opts::default());
        for i in 0..300 {
            let state = if (100..130).contains(&i) { PathState::WanDown } else { PathState::Ok };
            a.push(&env(t0() + Duration::seconds(i), samp("wlo1", IfaceRole::Wifi, state, 3.0)));
        }
        let router = |up| Record::Router(RouterSample { uptime_s: Some(up), ..Default::default() });
        a.push(&env(t0() + Duration::seconds(50), router(86_400)));
        a.push(&env(t0() + Duration::seconds(120), router(if reset { 5 } else { 86_470 })));
        let r = a.finish(&[]);
        let f = &ep(&r, "wlo1").finding;
        assert_eq!(f.confidence, want, "{case}: {f:#?}");
    }
}

/// Task 0544 (review 0541 f2): the web UI renders the cause label and the evidence line from its
/// locale files, so they name the WAN reconnect too, in English and Ukrainian.
#[test]
fn the_web_text_of_a_wan_uptime_reset_names_the_wan_reconnect() {
    let r = run(
        100..130,
        0..0,
        PathState::WanDown,
        vec![
            (50, Record::Router(RouterSample { uptime_s: Some(86_400), ..Default::default() })),
            (120, Record::Router(RouterSample { uptime_s: Some(5), ..Default::default() })),
        ],
    );
    let line = ep(&r, "wlo1").finding.evidence.iter().find(|e| e.msg.code == "a_router_reboot").expect("the WAN reset line");
    let en = include_str!("../../../../../src/web/ui/src/locale_en.ts");
    let page = format!("\"m.a_router_reboot\": \"{}\",", line.msg.text);
    assert!(en.contains(&page), "locale_en.ts has the Rust text: {page}");
    assert!(en.contains("\"report.ncause.router_reboot\": \"WAN reconnected\","), "locale_en.ts cause label");
    let uk = include_str!("../../../../../src/web/ui/src/locale_uk.ts");
    for key in ["\"m.a_router_reboot\":", "\"report.ncause.router_reboot\":"] {
        let l = uk.lines().find(|l| l.contains(key)).unwrap_or_default();
        assert!(l.contains("WAN") && l.contains("перепідключ") && !l.contains("перезавантаж"), "locale_uk.ts {key} {l}");
    }
}
