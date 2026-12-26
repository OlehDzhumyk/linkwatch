//! A pack of several sessions names the one that a network change ended (task 0446). Placeholders
//! only.

use super::*;
use lw_model::PathTarget;

const END: &str = "The session ended: path wlo1 joined another network at 2026-12-08 14:02 UTC+02:00.";

/// Two points; a network change ended the session of the first one.
fn sessions() -> [SessionResult; 2] {
    let ifaces = || vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 0, Some(-55.0), None)];
    let mut ended = mk_session("n1", "kitchen", None, 8.0, ifaces(), vec![]);
    ended.report.findings_msg = vec![lw_model::msg!(
        "f_network_changed",
        "The session ended: path {iface} joined another network at {at}.",
        iface = "wlo1",
        at = "2026-12-08 14:02 UTC+02:00"
    )];
    if let Some(meta) = &mut ended.meta {
        meta.targets = vec![PathTarget {
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            gateway_ip: None,
            gateway_mac: None,
            subnet: None,
            ssid: Some("TestNet".into()),
        }];
    }
    [ended, mk_session("n2", "bedroom", None, 8.0, ifaces(), vec![])]
}

#[test]
fn a_pack_of_two_sessions_shows_which_one_a_network_change_ended() {
    let sessions = sessions();
    let rows = [
        (SupportLang::En, RedactionLevel::Standard, "kitchen: ", END),
        (SupportLang::Uk, RedactionLevel::Standard, "kitchen: ", "Сесію завершено: шлях wlo1 приєднався до іншої мережі."),
        (SupportLang::En, RedactionLevel::Strict, "Point A: ", END),
    ];
    for (lang, redaction, point, text) in rows {
        let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
        let pack = build_pack(&input, &SupportOpts { lang, redaction: Some(redaction), ..Default::default() });
        let found: Vec<&String> = pack.findings.iter().filter(|f| f.contains(text)).collect();
        assert_eq!(found.len(), 1, "{lang:?} {redaction:?}: {:#?}", pack.findings);
        assert!(found[0].starts_with(point), "{lang:?} {redaction:?}: {}", found[0]);
        assert!(render_markdown(&pack).contains(text), "{lang:?} {redaction:?}");
        if redaction == RedactionLevel::Strict {
            let json = serde_json::to_string(&pack).unwrap();
            assert!(!json.contains("TestNet") && !json.contains("kitchen"), "{json}");
        }
    }
}

/// Task 0700 f1: with a router MAC that one session does not know, the pack says "probably" in each
/// language, with the reason of the weakest pair and not of the first one.
#[test]
fn a_pack_with_an_unknown_router_mac_does_not_confirm_the_network() {
    let session = |id: &str, mac: Option<&str>| {
        let mut s = mk_session(id, id, None, 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 0, Some(-55.0), None)], vec![]);
        (s.network.gateway_mac, s.network.bssids) = (mac.map(Into::into), Vec::new());
        s
    };
    let real = Some("02:11:22:33:44:55");
    let sessions = [session("p1", real), session("p2", real), session("p3", Some("02:00:00:00:00:00"))];
    let rows = [
        (
            SupportLang::En,
            "All 3 sessions are probably from the same network, but the router MAC is not known in at least one of them \
             (same gateway IP, subnet and ISP hop (gateway MAC unknown)).",
        ),
        (
            SupportLang::Uk,
            "Усі сеанси ({n}), ймовірно, з тієї самої мережі, але щонайменше в одному з них MAC шлюзу невідомий \
             (той самий IP шлюзу, підмережа і вузол провайдера (MAC шлюзу невідомий)).",
        ),
    ];
    for (lang, want) in rows {
        let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
        let pack = build_pack(&input, &SupportOpts { lang, ..Default::default() });
        assert!(pack.findings.contains(&want.replace("{n}", "3")), "{lang:?}: {:#?}", pack.findings);
        assert!(render_markdown(&pack).contains(&want.replace("{n}", "3")), "{lang:?}");
    }
}

/// Task 0700 f2: the group MAC of a gateway is in the security notes of the pack in each language, with
/// the cause that is no attack. The strict pack shows no address.
#[test]
fn a_pack_shows_the_group_mac_of_the_gateway_as_a_security_note() {
    const CAUSE: &str = "which names no device (a load balancer in multicast mode can cause this)";
    let [mut session, _] = sessions();
    session.report.security_events.push(format!(
        "01-01 12:00:00 [medium] gateway_group_mac (eth0): gateway 192.0.2.1 answered ARP with the multicast MAC 03:bf:00:00:00:01, {CAUSE}"
    ));
    for lang in [SupportLang::En, SupportLang::Uk] {
        for redaction in [RedactionLevel::Standard, RedactionLevel::Strict] {
            let input =
                SupportInput { sessions: std::slice::from_ref(&session), site: None, router_audit: None, cve: None, router_log: &[] };
            let pack = build_pack(&input, &SupportOpts { lang, redaction: Some(redaction), ..Default::default() });
            let md = render_markdown(&pack);
            for text in ["gateway_group_mac", CAUSE] {
                assert!(md.contains(text), "{lang:?} {redaction:?}: {:#?}", pack.security_notes);
            }
            assert!(!md.contains("03:bf:00:00:00:01"), "{lang:?} {redaction:?}: {:#?}", pack.security_notes);
        }
    }
}
