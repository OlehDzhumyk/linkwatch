//! The pack headline is the web headline (ADR 0002, task 0217): `verdict::headline` decides, the
//! pack only translates it. Synthetic data only.

use super::*;

#[test]
fn the_pack_headline_is_the_web_headline_and_follows_the_same_counts() {
    use crate::analyze::attribution::Attribution;
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let ifaces =
        || vec![mk_iface("eth0", IfaceRole::Ethernet, 99.0, 1, None, None), mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(-55.0), None)];
    let pack_of = |episodes: Vec<Episode>, audience| {
        let sv = mk_session("h1", "kitchen", None, 8.0, ifaces(), episodes);
        let web = crate::verdict::headline(&sv.report, None);
        let pack = build_pack(
            &SupportInput { sessions: &[sv], site: None, router_audit: None, cve: None, router_log: &[] },
            &SupportOpts { audience, lang: SupportLang::En, redaction: RedactionLevel::Standard, tolerance_s: 2.0 },
        );
        (web, pack)
    };
    let ep = |attribution, origin| {
        let mut e =
            mk_ep("eth0", IfaceRole::Ethernet, t0 + Duration::hours(2), 30, PathState::IspDown, Verdict::LineProblem, origin, false);
        e.finding.attribution = attribution;
        e
    };

    // A network line outage: the pack says what the web says.
    let (web, pack) = pack_of(vec![ep(Attribution::Network, IncidentOrigin::Network)], SupportAudience::Isp);
    assert_eq!(web.code, "line");
    assert_eq!(pack.verdict_headline, web.text);

    // An inconclusive outage is not a line fault: the headline says it could not be attributed.
    let (web, pack) = pack_of(vec![ep(Attribution::Inconclusive, IncidentOrigin::Network)], SupportAudience::Isp);
    assert_eq!(web.code, "inconclusive");
    assert_eq!(pack.verdict_headline, web.text);
    assert!(pack.verdict_headline.contains("could not be attributed"), "{}", pack.verdict_headline);

    // An observer outage is excluded: no fault headline at all.
    let (web, pack) = pack_of(vec![ep(Attribution::ObserverConfirmed, IncidentOrigin::Observer)], SupportAudience::Isp);
    assert_eq!(web.code, "all_ok_observer");
    assert_eq!(pack.verdict_headline, web.text);
}

#[test]
fn every_headline_code_has_a_ukrainian_pack_text() {
    use crate::verdict::{CODES, Headline};
    for code in CODES {
        let h = Headline { verdict: None, code, args: BTreeMap::new(), text: "english".into() };
        assert_eq!(i18n::headline_text(SupportLang::En, &h), "english");
        let uk = i18n::headline_text(SupportLang::Uk, &h);
        assert_ne!(uk, "english", "code {code} has no Ukrainian text");
        assert!(!uk.is_empty());
    }
}

/// A pack for the given sessions, and the web headline of the first one.
fn pack_and_web(sessions: &[SessionResult], lang: SupportLang) -> (crate::verdict::Headline, SupportPack) {
    let web = crate::verdict::headline(&sessions[0].report, None);
    let pack = build_pack(
        &SupportInput { sessions, site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: SupportAudience::Isp, lang, ..Default::default() },
    );
    (web, pack)
}

#[test]
fn a_healthy_cable_and_a_weak_but_clean_wifi_get_the_web_headline() {
    // Signal -72 dBm and many retries, but no Wi-Fi incident: a finding, never a Wi-Fi headline.
    let ifaces =
        vec![mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None), mk_iface("wlo1", IfaceRole::Wifi, 100.0, 0, Some(-72.0), Some(90.0))];
    let sv = mk_session("w1", "kitchen", None, 8.0, ifaces, vec![]);
    let (web, pack) = pack_and_web(&[sv], SupportLang::En);
    assert_eq!(web.code, "all_ok_clean");
    assert_eq!(pack.verdict_headline, web.text);
    assert!(!pack.readiness.do_not_file_isp_line_ticket, "no Wi-Fi fault without a Wi-Fi incident");
}
