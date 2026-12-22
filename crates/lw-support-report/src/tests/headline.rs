//! The pack headline is the web headline (ADR 0002, task 0217): `verdict::headline` decides, the
//! pack only translates it. Synthetic data only.

use super::wifi_only::{line_point, point};
use super::*;
use crate::analyze::TrustLevel;
use crate::analyze::attribution::Attribution;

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
            &SupportOpts { audience, lang: SupportLang::En, ..Default::default() },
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
    let (web, pack) = pack_of(vec![ep(Attribution::Network, IncidentOrigin::Network)], Audience::Isp);
    assert_eq!(web.code, "line");
    assert_eq!(pack.verdict_headline, web.text);

    // An inconclusive outage is not a line fault: the headline says it could not be attributed.
    let (web, pack) = pack_of(vec![ep(Attribution::Inconclusive, IncidentOrigin::Network)], Audience::Isp);
    assert_eq!(web.code, "inconclusive");
    assert_eq!(pack.verdict_headline, web.text);
    assert!(pack.verdict_headline.contains("could not be attributed"), "{}", pack.verdict_headline);

    // An observer outage is excluded: no fault headline at all.
    let (web, pack) = pack_of(vec![ep(Attribution::ObserverConfirmed, IncidentOrigin::Observer)], Audience::Isp);
    assert_eq!(web.code, "all_ok_observer");
    assert_eq!(pack.verdict_headline, web.text);
}

#[test]
fn a_session_without_a_measured_path_gets_the_web_headline_in_the_pack() {
    // Task 0383: no interface had link and an address all run. Never "healthy", in both languages.
    let unlinked = |name: &str, role| IfaceReport { iface: name.into(), role: Some(role), no_link_ticks: 600, ..Default::default() };
    let ifaces = vec![unlinked("eth0", IfaceRole::Ethernet), unlinked("wlan0", IfaceRole::Wifi)];
    let sv = mk_session("u1", "kitchen", None, 0.2, ifaces, vec![]);
    let (web, en) = pack_and_web(std::slice::from_ref(&sv), SupportLang::En);
    assert_eq!(web.code, "nothing_measured");
    assert_eq!(en.verdict_headline, web.text);
    let (_, uk) = pack_and_web(&[sv], SupportLang::Uk);
    assert_eq!(uk.verdict_headline, "Жодного шляху не виміряно: за весь сеанс жоден інтерфейс не мав з'єднання й адреси.");
}

#[test]
fn a_session_that_measured_almost_nothing_gets_the_web_headline_in_the_pack() {
    // Task 0390: link for the first minute of a 20 h run only. Never "healthy", in both languages.
    let eth = IfaceReport { iface: "eth0".into(), role: Some(IfaceRole::Ethernet), ticks: 60, no_link_ticks: 71_940, ..Default::default() };
    let sv = mk_session("l1", "kitchen", None, 20.0, vec![eth], vec![]);
    let (web, en) = pack_and_web(std::slice::from_ref(&sv), SupportLang::En);
    assert_eq!(web.code, "little_measured");
    assert_eq!(en.verdict_headline, web.text);
    let (_, uk) = pack_and_web(&[sv], SupportLang::Uk);
    assert_eq!(uk.verdict_headline, "Майже нічого не виміряно: шляхи мали з'єднання й адресу менш ніж 5% часу цього сеансу.");
}

/// Task 0628: a path whose state nobody could read. The pack says so, in both languages.
#[test]
fn a_session_that_nobody_could_read_gets_the_web_headline_in_the_pack() {
    let rows = [
        (0, "nothing_read", "Жодного шляху не виміряно: не вдалося прочитати стан одного чи кількох шляхів."),
        (60, "little_read", "Майже нічого не виміряно: менш ніж 5% часу цього сеансу. Не вдалося прочитати стан одного чи кількох шляхів."),
    ];
    for (ticks, code, text) in rows {
        let wifi = IfaceReport { iface: "wlo1".into(), role: Some(IfaceRole::Wifi), ticks, no_result_ticks: 71_940, ..Default::default() };
        let sv = mk_session("b1", "kitchen", None, 20.0, vec![wifi], vec![]);
        let (web, en) = pack_and_web(std::slice::from_ref(&sv), SupportLang::En);
        assert_eq!((web.code, &en.verdict_headline), (code, &web.text));
        assert_eq!(pack_and_web(&[sv], SupportLang::Uk).1.verdict_headline, text);
    }
}

/// A pack for the given sessions, and the web headline of the first one.
fn pack_and_web(sessions: &[SessionResult], lang: SupportLang) -> (crate::verdict::Headline, SupportPack) {
    let web = crate::verdict::headline(&sessions[0].report, None);
    let pack = build_pack(
        &SupportInput { sessions, site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Isp, lang, ..Default::default() },
    );
    (web, pack)
}

#[test]
fn a_healthy_cable_and_a_weak_but_clean_wifi_get_the_web_headline() {
    // Signal -72 dBm and many retries, but no Wi-Fi incident: a finding, never a Wi-Fi headline.
    let ifaces = vec![
        mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None),
        mk_iface("wlo1", IfaceRole::Wifi, 100.0, 0, Some(-72.0), Some(90.0)),
    ];
    let sv = mk_session("w1", "kitchen", None, 8.0, ifaces, vec![]);
    let (web, pack) = pack_and_web(&[sv], SupportLang::En);
    assert_eq!(web.code, "all_ok_clean");
    assert_eq!(pack.verdict_headline, web.text);
    assert!(!pack.readiness.do_not_file_isp_line_ticket, "no Wi-Fi fault without a Wi-Fi incident");
}

/// One session: a cable and a Wi-Fi path, with the given episodes.
fn dual(id: &str, wifi_signal: f64, episodes: Vec<Episode>) -> SessionResult {
    let ifaces = vec![
        mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None),
        mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(wifi_signal), None),
    ];
    mk_session(id, "kitchen", None, 8.0, ifaces, episodes)
}

#[test]
fn the_five_pack_only_cases_are_headline_codes_that_the_web_shares() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let at = t0 + Duration::hours(2);
    let wifi_drop = || mk_ep("wlo1", IfaceRole::Wifi, at, 20, PathState::LanDown, Verdict::WifiProblem, IncidentOrigin::Network, false);
    let line_drop = || mk_ep("eth0", IfaceRole::Ethernet, at, 30, PathState::IspDown, Verdict::LineProblem, IncidentOrigin::Network, false);
    let load_drop = || mk_ep("eth0", IfaceRole::Ethernet, at, 6, PathState::WanDown, Verdict::LineProblem, IncidentOrigin::Network, true);

    // A changed DHCP server outranks a line outage.
    let mut rogue = dual("r1", -55.0, vec![line_drop()]);
    rogue.report.security_events.push("01-01 12:00:00 [high] rogue_gateway (eth0): DHCP server changed from 192.0.2.1 to 192.0.2.9".into());
    rogue.report.last_dhcp_server_change = Some(t0);
    // A real network-caused Wi-Fi incident next to a healthy cable keeps the Wi-Fi headline.
    let wifi_only = dual("w2", -80.0, vec![wifi_drop()]);
    // Drops only during our own speed test.
    let load_only = dual("l1", -55.0, vec![load_drop()]);
    // Router resets that no incident names: never "clean".
    let mut resets = dual("t1", -55.0, vec![]);
    resets.report.router = Some(RouterReport { samples: 200, uptime_resets: 2, ..Default::default() });

    // Each row: the session, the code and the Ukrainian text (a literal: the pack function is not
    // its own expectation, task 0263 item 7).
    let uk_rows = [
        (
            rogue,
            "dhcp_server_changed",
            "Під час сеансу змінився DHCP-сервер локальної мережі — перевірте, чи немає іншого роутера або DHCP-сервера, перш ніж звинувачувати провайдера.",
        ),
        (wifi_only, "wifi_weak", "Кабель працював стабільно, а Wi-Fi обривався: слабкий сигнал (медіана -80 dBm)."),
        (load_only, "all_ok_load", "Мережа працювала нормально (обривів під час нашого тесту швидкості виключено: 1)."),
        (
            resets,
            "router_resets",
            "Телеметрія роутера показує скидання WAN або лічильника часу роботи під час сеансу; жоден окремий обрив не вказує на роутер.",
        ),
    ];
    for (sv, code, uk) in uk_rows {
        for lang in [SupportLang::En, SupportLang::Uk] {
            let (web, pack) = pack_and_web(std::slice::from_ref(&sv), lang);
            assert_eq!(web.code, code);
            let want = if lang == SupportLang::En { web.text.as_str() } else { uk };
            assert_eq!(pack.verdict_headline, want, "{code} {lang:?}");
        }
    }

    // Sessions of different networks: only the pack compares sessions, so only it can know. It
    // still says what `verdict` says with that fact, and the web never sees it.
    let mut other = dual("n2", -55.0, vec![]);
    other.network =
        NetworkFingerprint { gateway_mac: Some("02:22:33:44:55:99".into()), subnet: Some("10.20.0.0/24".into()), ..Default::default() };
    let sessions = [dual("n1", -55.0, vec![]), other];
    let mut basis = crate::verdict::basis(&sessions[0].report);
    basis.counts.evidence.other_network = true;
    let expected = basis.headline(None);
    assert_eq!(expected.code, "other_network");
    let (web, pack) = pack_and_web(&sessions, SupportLang::En);
    assert_eq!(web.code, "all_ok_clean");
    assert_eq!(pack.verdict_headline, expected.text);
}

#[test]
fn a_wifi_only_session_that_fails_beside_a_clean_concurrent_cable_session_is_a_wifi_fault() {
    // The cable on the same router stayed up: no layer at or beyond the router failed for the
    // Wi-Fi host, also when its one path named a layer from its own evidence (ADR 0010).
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let pack_for = |state, cause, audience| {
        let drop = |m: i64| Episode {
            one_path: true,
            ..mk_ep("wlo1", IfaceRole::Wifi, t0 + Duration::minutes(m), 20, state, cause, IncidentOrigin::Network, false)
        };
        let cable = mk_session("c1", "P1", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None)], vec![]);
        let wifi_iface = vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 2, Some(-60.0), None)];
        let wifi = mk_session("w1", "P2", None, 8.0, wifi_iface, vec![drop(60), drop(180)]);
        build_pack(
            &SupportInput { sessions: &[cable, wifi], site: None, router_audit: None, cve: None, router_log: &[] },
            &SupportOpts { audience, ..Default::default() },
        )
    };
    let pack_of = |state, cause| pack_for(state, cause, Audience::Isp);
    let rows = [
        (PathState::LanDown, Verdict::SinglePath),
        (PathState::IspDown, Verdict::LineProblem),
        (PathState::WanDown, Verdict::InternetProblem),
        (PathState::WanDown, Verdict::UpstreamProblem),
    ];
    for (state, cause) in rows {
        let pack = pack_of(state, cause);
        assert!(pack.readiness.do_not_file_isp_line_ticket, "{cause:?}: {:?}", pack.readiness);
        assert_eq!(pack.readiness.suggested_audience, Some(Audience::Landlord), "{cause:?}");
        assert!(pack.asks.iter().any(|a| a.code == "landlord_wired_hallway_ap"), "{cause:?}: {:?}", pack.asks);
        assert!(pack.asks.iter().all(|a| a.code != "isp_check_access_line"), "{cause:?}: {:?}", pack.asks);
        assert!(pack.verdict_headline.contains("Wi-Fi failed"), "{cause:?}: {}", pack.verdict_headline);
    }
    // A one-path DNS failure proves that the radio carried traffic: it is no Wi-Fi fault.
    let pack = pack_of(PathState::DnsDown, Verdict::Dns);
    assert!(!pack.verdict_headline.contains("Wi-Fi failed"), "{}", pack.verdict_headline);
    assert_ne!(pack.readiness.suggested_audience, Some(Audience::Landlord), "{}", pack.verdict_headline);
    // Review 0300 R4: no finding calls it a local Wi-Fi issue, and no audience gets Wi-Fi asks.
    for audience in [Audience::Isp, Audience::Landlord, Audience::Admin] {
        let pack = pack_for(PathState::DnsDown, Verdict::Dns, audience);
        assert!(pack.findings.iter().all(|f| !f.contains("Wi-Fi issue")), "{audience:?}: {:?}", pack.findings);
        let wifi_asks = ["landlord_wired_hallway_ap", "landlord_avoid_wireless_repeaters", "admin_wifi_channel_placement"];
        assert!(pack.asks.iter().all(|a| !wifi_asks.contains(&a.code.as_str())), "{audience:?}: {:?}", pack.asks);
    }
}

#[test]
fn only_a_dhcp_server_change_sets_the_dhcp_headline() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let line = mk_ep(
        "eth0",
        IfaceRole::Ethernet,
        t0 + Duration::hours(2),
        30,
        PathState::IspDown,
        Verdict::LineProblem,
        IncidentOrigin::Network,
        false,
    );
    let with_event = |detail: &str| {
        let mut sv = dual("g1", -55.0, vec![line.clone()]);
        sv.report.security_events.push(format!("01-01 12:00:00 [high] rogue_gateway (eth0): {detail}"));
        // The analyzer sets the change time for a DHCP server change only (stage `context`).
        sv.report.last_dhcp_server_change = detail.starts_with("DHCP").then_some(t0);
        sv
    };
    // The readiness and the asks read the same one DHCP rule as the headline (task 0498).
    let rogue = |pack: &SupportPack| {
        let warned = pack.readiness.warning_codes.iter().any(|c| c == "warn_rogue_dhcp_local");
        let asked = pack.asks.iter().any(|a| a.code == "local_rogue_dhcp");
        (warned, pack.readiness.do_not_file_isp_line_ticket, asked)
    };
    let (web, pack) = pack_and_web(&[with_event("default gateway changed from 192.0.2.1 to 192.0.2.254")], SupportLang::En);
    assert_eq!(web.code, "line", "a gateway change is no DHCP evidence");
    assert_eq!(pack.verdict_headline, web.text);
    assert_eq!(rogue(&pack), (false, false, false), "a gateway change: {:?} {:?}", pack.readiness, pack.asks);
    let (web, pack) = pack_and_web(&[with_event("DHCP server changed from 192.0.2.1 to 192.0.2.99")], SupportLang::Uk);
    assert_eq!(web.code, "dhcp_server_changed");
    assert_eq!(pack.verdict_headline, i18n::headline_text(SupportLang::Uk, &web));
    assert_eq!(rogue(&pack), (true, true, true), "a DHCP server change: {:?} {:?}", pack.readiness, pack.asks);
    assert!(!web.text.contains("second") && !web.text.contains("secondary"), "claims more than a change: {}", web.text);
}

#[test]
fn a_single_path_with_only_speed_test_drops_names_them() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let load = mk_ep(
        "eth0",
        IfaceRole::Ethernet,
        t0 + Duration::hours(1),
        6,
        PathState::WanDown,
        Verdict::SinglePath,
        IncidentOrigin::Network,
        true,
    );
    let sv = mk_session("s1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.9, 1, None, None)], vec![load]);
    let (web, pack) = pack_and_web(&[sv], SupportLang::En);
    assert_ne!(web.code, "single_clean", "{}", web.text);
    assert!(web.text.contains("speed test"), "{}", web.text);
    assert_eq!(pack.verdict_headline, web.text);
}

#[test]
fn a_clean_single_cable_path_never_advises_a_cable_in_the_pack() {
    // Task 0294: one Ethernet path, clean or with speed-test drops only. The pack and its
    // Markdown carry the web headline in both languages; only a Wi-Fi path gets the cable advice.
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    for (name, role) in [("eth0", IfaceRole::Ethernet), ("wlo1", IfaceRole::Wifi)] {
        let load = mk_ep(name, role, t0 + Duration::hours(1), 6, PathState::WanDown, Verdict::SinglePath, IncidentOrigin::Network, true);
        for episodes in [vec![], vec![load]] {
            let sv = mk_session("s1", "kitchen", None, 8.0, vec![mk_iface(name, role, 100.0, 0, None, None)], episodes);
            for lang in [SupportLang::En, SupportLang::Uk] {
                let (web, pack) = pack_and_web(std::slice::from_ref(&sv), lang);
                assert!(matches!(web.code, "single_clean" | "single_load"), "{name}: {}", web.code);
                assert_eq!(pack.verdict_headline, i18n::headline_text(lang, &web));
                assert!(render_markdown(&pack).contains(&pack.verdict_headline), "{name}: no headline in the Markdown");
                let h = pack.verdict_headline.to_lowercase();
                let cable = h.contains("cable") || h.contains("ethernet") || h.contains("кабель");
                assert_eq!(cable, role == IfaceRole::Wifi, "{name} {lang:?}: {h}");
            }
        }
    }
}

#[test]
fn a_line_outage_of_one_path_does_not_say_every_path_and_keeps_the_router_caveat() {
    // Task 0299/0300 (ADR 0010): one Wi-Fi path named the line from its own evidence.
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let pack_of = |flags: &[bool], lang| {
        let line = |(one_path, m): (bool, i64)| Episode {
            one_path,
            ..mk_ep(
                "wlo1",
                IfaceRole::Wifi,
                t0 + Duration::minutes(m),
                120,
                PathState::IspDown,
                Verdict::LineProblem,
                IncidentOrigin::Network,
                false,
            )
        };
        let wifi_iface = vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 2, Some(-60.0), None)];
        let eps = flags.iter().copied().zip([60, 180, 300]).map(line).collect();
        let s = mk_session("w1", "P2", None, 8.0, wifi_iface, eps);
        build_pack(
            &SupportInput { sessions: &[s], site: None, router_audit: None, cve: None, router_log: &[] },
            &SupportOpts { audience: Audience::Isp, lang, ..Default::default() },
        )
    };
    let ask = |p: &SupportPack| p.asks.iter().find(|a| a.code == "isp_check_access_line").map(|a| a.rationale.clone());
    let en = pack_of(&[true, true], SupportLang::En);
    let rat = ask(&en).expect("the line ask");
    assert!(!rat.contains("every monitored path"), "{rat}");
    assert!(rat.ends_with(crate::verdict::ROUTER_NOT_EXCLUDED), "{rat}");
    assert!(en.verdict_headline.ends_with(crate::verdict::ROUTER_NOT_EXCLUDED), "{}", en.verdict_headline);
    let uk = ask(&pack_of(&[true, true], SupportLang::Uk)).expect("the line ask");
    assert!(uk.ends_with(crate::i18n::router_not_excluded(SupportLang::Uk)), "{uk}");
    // The same outages proved by two paths of the session keep the "every path" text.
    let rat = ask(&pack_of(&[false, false], SupportLang::En)).expect("the line ask");
    assert!(rat.contains("every monitored path"), "{rat}");
    // Task 0352 (0300 R7): two outages that two paths saw and one that one path saw alone. Neither
    // "the one monitored path" nor "every path" is true for all three.
    for (lang, never, caveat) in [
        (SupportLang::En, ["on the one monitored path", "every monitored path"], crate::verdict::ROUTER_NOT_EXCLUDED),
        (SupportLang::Uk, ["на єдиному відстежуваному", "на всіх відстежуваних"], crate::i18n::router_not_excluded(SupportLang::Uk)),
    ] {
        let rat = ask(&pack_of(&[false, false, true], lang)).expect("the line ask");
        assert!(never.iter().all(|claim| !rat.contains(claim)), "{rat}");
        assert!(rat.contains('3') && rat.ends_with(caveat), "{rat}");
    }
}

/// Task 0413 (rule M15): with 2+ sessions the headline is the one without a polluted point: not its
/// paths, episodes, incident counts or `f_degraded`. State table: tasks/0413-pack-headline-evening-polluted.md.
/// With every point polluted the headline says so (task 0414, tasks/0414-pack-headline-all-polluted.md).
#[test]
fn the_pack_headline_leaves_out_a_polluted_point() {
    use TrustLevel::{Clean, Polluted};
    let a = || point("a", Clean, false, false);
    let c = || point("c", Clean, false, false);
    // Polluted B with one episode of a kind that only one incident count holds.
    let b_with = |origin, attribution, speedtest| {
        let mut b = line_point("b", Polluted);
        let ep = &mut b.report.episodes[0];
        (ep.origin, ep.finding.attribution, ep.speedtest_active) = (origin, attribution, speedtest);
        let r = &mut b.report;
        r.network_incidents = 0;
        r.observer_incidents = u32::from(origin == IncidentOrigin::Observer);
        r.load_incidents = u32::from(speedtest);
        r.inconclusive_incidents = u32::from(attribution == Attribution::Inconclusive);
        b
    };
    let degraded = || {
        let mut b = point("b", Polluted, false, false);
        let args = BTreeMap::from([("iface".to_string(), "wlo1".to_string()), ("pct".to_string(), "40".to_string())]);
        b.report.findings_msg.push(Msg { code: "f_degraded".into(), text: String::new(), args });
        b
    };
    let healthy = "All monitored paths are healthy with no drops recorded.";
    let single = "Monitoring a single path cleanly (connect Ethernet alongside Wi-Fi to isolate Wi-Fi vs ISP faults).";
    let line = "The one path reached the router but failed at the provider's first hop: likely the line. \
                With one path, the router itself is not excluded.";
    let none_clean = "Every measuring point was busy or faulty, so no point can confirm a network fault.";
    let only_polluted = "Only busy or faulty points measured; the other points measured nothing.";
    let unlinked = IfaceReport { iface: "eth0".into(), role: Some(IfaceRole::Ethernet), no_link_ticks: 600, ..Default::default() };
    let no_data = mk_session("c", "c", None, 0.2, vec![unlinked], vec![]);
    let b = || line_point("b", Polluted);
    let d = || line_point("d", Polluted);
    let rows = [
        ("only polluted B fails, 2 sessions", vec![a(), line_point("b", Polluted)], single),
        ("polluted B degraded", vec![a(), degraded(), c()], healthy),
        ("polluted B observer incident", vec![a(), b_with(IncidentOrigin::Observer, Attribution::ObserverConfirmed, false), c()], healthy),
        ("polluted B load drop", vec![a(), b_with(IncidentOrigin::Network, Attribution::Network, true), c()], healthy),
        ("polluted B inconclusive", vec![a(), b_with(IncidentOrigin::Network, Attribution::Inconclusive, false), c()], healthy),
        ("polluted B alone", vec![line_point("b", Polluted)], line),
        ("every point polluted, 2 sessions", vec![b(), d()], none_clean),
        ("every point polluted, 3 sessions", vec![b(), d(), point("e", Polluted, true, false)], none_clean),
        // A point with no data is not polluted: it is the one counted point. Polluted B measured, so
        // the pack does not say that no path was measured (task 0453, review 0414 r1 f1).
        ("polluted B, clean C with no data", vec![b(), no_data], only_polluted),
    ];
    let (got, want): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|(name, sessions, want)| ((name, pack_and_web(&sessions, SupportLang::En).1.verdict_headline), (name, want.to_string())))
        .unzip();
    assert_eq!(got, want);
    // A pack with no session has no polluted point to name.
    let empty = SupportInput { sessions: &[], site: None, router_audit: None, cve: None, router_log: &[] };
    assert_eq!(build_pack(&empty, &SupportOpts::default()).verdict_headline, "Waiting for enough samples to classify path health.");
}

/// Task 0414: the pack in Ukrainian says that every point was unreliable.
#[test]
fn the_ukrainian_pack_says_that_every_point_was_polluted() {
    let sessions = [line_point("b", TrustLevel::Polluted), line_point("d", TrustLevel::Polluted)];
    assert_eq!(
        pack_and_web(&sessions, SupportLang::Uk).1.verdict_headline,
        "Усі точки вимірювання були перевантажені або несправні, тому жодна не може підтвердити збій мережі."
    );
}

/// A Wi-Fi-only point with one drop during its own speed test, at `at_h`.
fn load_point(label: &str, level: TrustLevel, at_h: i64) -> SessionResult {
    let at = DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::hours(at_h);
    let ep = mk_ep("wlo1", IfaceRole::Wifi, at, 6, PathState::WanDown, Verdict::SinglePath, IncidentOrigin::Network, true);
    let ifaces = vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(-60.0), None)];
    let mut s = mk_session(label, label, None, 8.0, ifaces, vec![ep]);
    s.report.observer_trust.level = level;
    s
}

/// A Wi-Fi-only point that stayed up, with these idle and loaded RTT medians (ms).
fn rtt_point(label: &str, level: TrustLevel, idle: f64, loaded: Option<f64>) -> SessionResult {
    let mut s = point(label, level, false, false);
    (s.report.ifaces[0].net_rtt_med, s.report.ifaces[0].loaded_net_rtt_med) = (Some(idle), loaded);
    s
}

/// The bufferbloat ask of a pack (severity, number of quoted times, rationale) and whether the
/// pack redirects it as "drops only under load".
fn load_answer(pack: &SupportPack) -> (Option<(Severity, usize, String)>, bool) {
    let ask = pack.asks.iter().find(|a| a.code == "sqm_or_bridge_mode");
    let ask = ask.map(|a| (a.severity, a.evidence_timestamps.len(), a.rationale.clone()));
    (ask, pack.readiness.warning_codes.iter().any(|c| c == "warn_load_provoked_only"))
}

/// Task 0415 (review 0413 r1 f1, rule M15): with 2+ sessions the load drops and the RTT of a
/// polluted point give no bufferbloat ask and no "under load only" redirect, which the headline
/// would deny. State table: tasks/0415-pack-load-polluted.md.
#[test]
fn a_polluted_point_gives_no_load_ask_and_no_load_redirect() {
    use TrustLevel::{Clean, Polluted};
    let a = || point("a", Clean, false, false);
    let c = || point("c", Clean, false, false);
    let drop_b = |level| load_point("b", level, 2);
    // The ask with this severity, loaded RTT peak, idle RTT and number of load drops.
    let ask = |severity, peak, idle, drops: u32| {
        let rationale = i18n::ask_bufferbloat_rat(SupportLang::En, peak, Some(idle), drops);
        Some((severity, drops as usize, rationale))
    };
    let medium = || ask(Severity::Medium, None, 12.4, 1);
    let rows = [
        ("polluted B load drop", vec![a(), drop_b(Polluted), c()], None, false),
        ("clean A and polluted B drop", vec![load_point("a", Clean, 1), drop_b(Polluted), c()], medium(), true),
        ("polluted B high loaded RTT", vec![a(), rtt_point("b", Polluted, 12.4, Some(400.0)), c()], None, false),
        // 160 ms is 3 times the idle RTT of B, not of A.
        ("polluted B low idle RTT", vec![rtt_point("b", Polluted, 12.4, None), rtt_point("a", Clean, 60.0, Some(160.0)), c()], None, false),
        (
            "clean B high loaded RTT",
            vec![a(), rtt_point("b", Clean, 12.4, Some(400.0)), c()],
            ask(Severity::Info, Some(400.0), 12.4, 0),
            false,
        ),
        ("polluted B alone", vec![drop_b(Polluted)], medium(), true),
        ("every point polluted", vec![drop_b(Polluted), load_point("d", Polluted, 3)], None, false),
    ];
    let (got, want): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|(name, sessions, ask, load_only)| {
            ((name, load_answer(&pack_and_web(&sessions, SupportLang::En).1)), (name, (ask, load_only)))
        })
        .unzip();
    assert_eq!(got, want);
}

/// Task 0415: the host incidents of a polluted point stay counted as excluded: no ask reads them.
#[test]
fn the_observer_incidents_of_a_polluted_point_stay_as_measured() {
    let mut b = line_point("b", TrustLevel::Polluted);
    b.report.episodes[0].origin = IncidentOrigin::Observer;
    (b.report.network_incidents, b.report.observer_incidents) = (0, 1);
    let sessions = [point("a", TrustLevel::Clean, false, false), b];
    let (_, pack) = pack_and_web(&sessions, SupportLang::En);
    assert!(pack.ruled_out.items.contains(&i18n::ro_observer_excluded(SupportLang::En, 1)), "{:?}", pack.ruled_out.items);
    assert_eq!(load_answer(&pack), (None, false));
}

/// One point for the evidence rows: a cable and a Wi-Fi path with the given observer trust.
fn trusted(level: TrustLevel) -> SessionResult {
    let mut s = dual("e1", -55.0, vec![]);
    s.report.observer_trust.level = level;
    s
}

fn on_other_network(mut s: SessionResult) -> SessionResult {
    s.network =
        NetworkFingerprint { gateway_mac: Some("02:22:33:44:55:99".into()), subnet: Some("10.20.0.0/24".into()), ..Default::default() };
    s
}

fn with_dhcp_change(mut s: SessionResult) -> SessionResult {
    s.report.last_dhcp_server_change = DateTime::from_timestamp(1_800_000_000, 0);
    s
}

/// `s` with its Wi-Fi path only.
fn without_cable(mut s: SessionResult) -> SessionResult {
    s.report.ifaces.retain(|i| i.role == Some(IfaceRole::Wifi));
    s
}

/// Task 0436 (review 0414 r1 f5; owner 2026-12-08): "other network" and "DHCP server changed" keep
/// their place before "every point polluted", and then say that every point was busy.
#[test]
fn an_evidence_headline_says_when_every_point_was_busy() {
    use TrustLevel::{Clean, Polluted};
    let other = [
        "Sessions come from different networks — compare metrics separately before filing one ticket",
        "Сеанси записано в різних мережах — оцінюйте їх окремо до подачі спільного звернення",
    ];
    let dhcp = [
        "The DHCP server of the LAN changed during the session — check for another router or DHCP server before blaming the ISP",
        "Під час сеансу змінився DHCP-сервер локальної мережі — перевірте, чи немає іншого роутера або DHCP-сервера, перш ніж звинувачувати провайдера",
    ];
    let busy = [", and every point was busy.", ". Усі точки вимірювання були перевантажені."];
    let plain = [".", "."];
    let all_busy_dhcp = vec![without_cable(with_dhcp_change(trusted(Polluted))), without_cable(trusted(Polluted))];
    let rows = [
        ("other network, every point polluted", vec![trusted(Polluted), on_other_network(trusted(Polluted))], other, busy),
        ("DHCP changed, every point polluted, no cable", all_busy_dhcp, dhcp, busy),
        ("other network, one clean point", vec![trusted(Polluted), on_other_network(trusted(Clean))], other, plain),
        ("DHCP changed, one clean point", vec![trusted(Polluted), with_dhcp_change(trusted(Clean))], dhcp, plain),
    ];
    let headline = |sessions: &[SessionResult], lang| {
        let input = SupportInput { sessions, site: None, router_audit: None, cve: None, router_log: &[] };
        build_pack(&input, &SupportOpts { lang, ..Default::default() }).verdict_headline
    };
    let (got, want): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|(name, sessions, text, end)| {
            let got = [SupportLang::En, SupportLang::Uk].map(|lang| headline(&sessions, lang));
            ((name, got), (name, [format!("{}{}", text[0], end[0]), format!("{}{}", text[1], end[1])]))
        })
        .unzip();
    assert_eq!(got, want);
    let empty = headline(&[], SupportLang::En);
    assert!(!empty.contains("busy"), "no sessions: {empty}");
}

/// A point that was seen for 600 ticks and never had link and an address: it has no data.
fn unlinked_point(label: &str) -> SessionResult {
    let wlan = IfaceReport { iface: "wlo1".into(), role: Some(IfaceRole::Wifi), no_link_ticks: 600, ..Default::default() };
    mk_session(label, label, None, 8.0, vec![wlan], vec![])
}

/// Task 0453 (review 0414 r1 f1): polluted points measured and the clean point has no data. The
/// pack must not say that no path was measured, and the sentence names no layer. Rows with data on
/// a clean point, with every point polluted and with no point keep their sentence.
#[test]
fn a_pack_where_only_polluted_points_measured_does_not_say_that_nothing_was_measured() {
    use TrustLevel::{Clean, Polluted};
    let only = [
        "Only busy or faulty points measured; the other points measured nothing.",
        "Дані дали лише перевантажені або несправні точки; решта точок нічого не виміряла.",
    ];
    let clean_c = point("c", Clean, false, false);
    let web_c = crate::verdict::headline(&clean_c.report, None).text;
    let rows = [
        ("polluted B, clean C no data", vec![point("b", Polluted, false, false), unlinked_point("c")], only.map(String::from)),
        (
            "polluted B and D, clean C no data",
            vec![point("b", Polluted, false, false), point("d", Polluted, true, false), unlinked_point("c")],
            only.map(String::from),
        ),
        ("polluted B, clean C with data", vec![point("b", Polluted, false, false), clean_c], [web_c, String::new()]),
    ];
    for (name, sessions, want) in rows {
        let [en, uk] = [SupportLang::En, SupportLang::Uk].map(|lang| pack_and_web(&sessions, lang).1.verdict_headline);
        assert_eq!(en, want[0], "{name}");
        if !want[1].is_empty() {
            assert_eq!(uk, want[1], "{name}");
        }
        assert!(!en.contains("No path was measured"), "{name}: {en}");
    }
    // Every point polluted keeps its own sentence; one session alone is not polluted (nothing to compare).
    let all = [point("b", Polluted, false, false), point("d", Polluted, false, false)];
    assert!(pack_and_web(&all, SupportLang::En).1.verdict_headline.starts_with("Every measuring point was busy or faulty"));
    let alone = [unlinked_point("c")];
    assert!(pack_and_web(&alone, SupportLang::En).1.verdict_headline.starts_with("No path was measured"));
}
