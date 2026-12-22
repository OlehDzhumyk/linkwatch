//! The words of each ask, of the evening-surge finding and of the point status (task 0369, review
//! 0367 r1 f1): a swap of two codes, two i18n calls or two of their arguments fails here.

use super::*;
use crate::asks::AskWords;
use crate::facts::PackFacts;
use crate::points::status_word;
use crate::redact::Redactor;
use lw_core::pack_rules::{Ask, OutagePaths, PointStatus};

/// One ask kind: its code, its summary and its rationale for the facts of [`words_of`].
struct Row {
    kind: AskKind,
    code: &'static str,
    sum: fn(SupportLang) -> &'static str,
    rat: fn(SupportLang) -> String,
}

fn rows() -> [Row; 11] {
    use i18n::*;
    [
        Row { kind: AskKind::RogueDhcp, code: "local_rogue_dhcp", sum: ask_rogue_dhcp_sum, rat: |l| ask_rogue_dhcp_rat(l).into() },
        Row {
            kind: AskKind::IspAccessLine,
            code: "isp_check_access_line",
            sum: |l| ask_isp_line_sum(l, true),
            rat: |l| ask_isp_line_rat(l, 9, 2, false, OutagePaths::Every),
        },
        Row { kind: AskKind::Router, code: "replace_or_inspect_router", sum: ask_router_sum, rat: |l| ask_router_rat(l, 3, 4, true) },
        Row {
            kind: AskKind::Dns,
            code: "dns_resolver_check",
            sum: ask_dns_sum,
            // Review r1 f5: the 3 DNS incidents without the router cause, and no class counts of the router ones.
            rat: |l| ask_dns_rat(l, 3),
        },
        Row {
            kind: AskKind::DnsRouter,
            code: "dns_router_check",
            sum: ask_dns_router_sum,
            rat: |l| format!("{} {}", ask_dns_router_rat(l, 2), dns_classes_line(l, &dns_counts())),
        },
        Row {
            kind: AskKind::Bufferbloat,
            code: "sqm_or_bridge_mode",
            sum: ask_bufferbloat_sum,
            rat: |l| ask_bufferbloat_rat(l, Some(300.0), Some(20.0), 6),
        },
        Row {
            kind: AskKind::EveningCongestion,
            code: "isp_evening_congestion",
            sum: ask_evening_congestion_sum,
            rat: |l| ask_evening_congestion_rat(l).into(),
        },
        Row {
            kind: AskKind::LandlordWiredAp,
            code: "landlord_wired_hallway_ap",
            sum: ask_landlord_poe_sum,
            rat: |l| ask_landlord_poe_rat(l, None, None),
        },
        Row {
            kind: AskKind::LandlordNoRepeaters,
            code: "landlord_avoid_wireless_repeaters",
            sum: ask_landlord_no_repeater_sum,
            rat: |l| ask_landlord_no_repeater_rat(l).into(),
        },
        Row {
            kind: AskKind::AdminWifi,
            code: "admin_wifi_channel_placement",
            sum: ask_admin_wifi_sum,
            rat: |l| ask_admin_wifi_rat(l, Some(-77.0), Some(123.0)),
        },
        Row {
            kind: AskKind::FirmwareHardening,
            code: "admin_firmware_hardening",
            sum: ask_sec_hardening_sum,
            rat: |l| ask_sec_hardening_rat(l, &[], 0, 0),
        },
    ]
}

/// The DNS queries per class of each `dns_router` incident of [`evidence_session`] (task 0224).
fn one_router_incident() -> lw_model::DnsClassCounts {
    let mut c = lw_model::DnsClassCounts::default();
    (c.router.fail, c.provider.ok, c.public.fail, c.public.ok) = (3, 2, 1, 4);
    c
}

/// The counts of the two `dns_router` incidents.
fn dns_counts() -> lw_model::DnsClassCounts {
    let mut c = one_router_incident();
    c.merge(&one_router_incident());
    c
}

/// A session with 2 line, 7 upstream, 3 router and 5 DNS incidents, one hour apart: the counts
/// of the ISP, router and DNS asks come from these (task 0176). The first 2 DNS incidents have the
/// cause `dns_router` (task 0224).
fn evidence_session() -> SessionResult {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let causes = [(Verdict::LineProblem, 2), (Verdict::UpstreamProblem, 7), (Verdict::RouterProblem, 3), (Verdict::Dns, 5)];
    let eps = causes.into_iter().flat_map(|(c, n)| std::iter::repeat_n(c, n)).enumerate().map(|(h, cause)| {
        let start = t0 + Duration::hours(h as i64);
        let mut e = mk_ep("eth0", IfaceRole::Ethernet, start, 30, PathState::WanDown, cause, IncidentOrigin::Network, false);
        if cause == Verdict::Dns && h < 14 {
            e.finding.network_causes = vec![lw_core::analyze::attribution::NetworkCause::DnsRouter];
            e.finding.dns_classes = Some(one_router_incident());
        }
        e
    });
    mk_session("s1", "kitchen", None, 20.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 98.5, 17, None, None)], eps.collect())
}

/// The ask of `due` in `lang`, with a different number in each fact that a rationale quotes.
fn words_of(due: &Ask, lang: SupportLang) -> SupportAsk {
    words_in(&[evidence_session()], due, lang)
}

/// The ask of `due` in `lang` for the pack of `sessions`.
fn words_in(sessions: &[SessionResult], due: &Ask, lang: SupportLang) -> SupportAsk {
    let input = SupportInput { sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    let redactor = Redactor::new(RedactionLevel::Standard, &[]);
    let mut f = PackFacts::collect(&[], &redactor);
    (f.router_resets, f.total_load_incidents) = (4, 6);
    (f.loaded_rtt_peak, f.idle_rtt_med, f.worst_signal, f.max_retry_rate) = (Some(300.0), Some(20.0), Some(-77.0), Some(123.0));
    let stamps = crate::incident_rows::build(&[], &input, &redactor, lang, Audience::Isp).stamps;
    let words = AskWords { lang, input: &input, f: &f, points: &[], stamps: &stamps, has_docsis: false, host_continuous_uptime: true };
    words.ask(due)
}

#[test]
fn each_ask_kind_has_its_own_code_summary_and_rationale() {
    let rows = rows();
    for lang in [SupportLang::En, SupportLang::Uk] {
        for row in &rows {
            let ask = words_of(&Ask { kind: row.kind, severity: Severity::High, target: Audience::Admin }, lang);
            assert_eq!(ask.code, row.code, "{:?}", row.kind);
            assert_eq!(ask.summary, (row.sum)(lang), "{lang:?} {:?}", row.kind);
            assert_eq!(ask.rationale, (row.rat)(lang), "{lang:?} {:?}", row.kind);
            // Only the asks with evidence quote times: the ISP ask its 2 line times.
            let want = match row.kind {
                AskKind::IspAccessLine => 2,
                AskKind::Router => 3,
                // Review r1 f5: each DNS ask quotes only the incidents of its cause.
                AskKind::Dns => 3,
                AskKind::DnsRouter => 2,
                _ => 0,
            };
            assert_eq!(ask.evidence_timestamps.len(), want, "{lang:?} {:?}", row.kind);
        }
        // The table itself names each code and each text once, so a row cannot hide a swap.
        let distinct = |v: Vec<String>| v.iter().collect::<std::collections::BTreeSet<_>>().len();
        assert_eq!(distinct(rows.iter().map(|r| r.code.to_string()).collect()), rows.len());
        assert_eq!(distinct(rows.iter().map(|r| (r.sum)(lang).to_string()).collect()), rows.len(), "{lang:?}");
        assert_eq!(distinct(rows.iter().map(|r| (r.rat)(lang)).collect()), rows.len(), "{lang:?}");
    }
}

/// Two `dns` incidents of the router with no provider class asked: router 4 of 4 failed (a
/// timeout), public 3 of 3 answered (`a_dns_router_or_upstream`).
fn router_or_upstream_session() -> SessionResult {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let eps = (0..2).map(|h| {
        let start = t0 + Duration::hours(h);
        let mut e = mk_ep("eth0", IfaceRole::Ethernet, start, 30, PathState::WanDown, Verdict::Dns, IncidentOrigin::Network, false);
        e.finding.network_causes = vec![lw_core::analyze::attribution::NetworkCause::DnsRouter];
        let mut c = lw_model::DnsClassCounts::default();
        (c.router.fail, c.public.ok) = (4, 3);
        e.finding.dns_classes = Some(c);
        e
    });
    mk_session("s1", "kitchen", None, 2.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.5, 2, None, None)], eps.collect())
}

/// Review 0489 r1 f4: when no router incident had a provider class that answered, the router DNS
/// ask does not say "check the router's relay" and does not call the unasked class "answered".
#[test]
fn the_router_dns_ask_names_no_unasked_class_when_no_provider_class_was_asked() {
    let due = Ask { kind: AskKind::DnsRouter, severity: Severity::Medium, target: Audience::Admin };
    for lang in [SupportLang::En, SupportLang::Uk] {
        let ask = words_in(&[router_or_upstream_session()], &due, lang);
        assert_eq!((ask.code.as_str(), ask.evidence_timestamps.len()), ("dns_router_check", 2), "{lang:?}");
        for bad in ["relay", "ретранслятор", "provider's or public", "провайдера чи публічні"] {
            assert!(!ask.summary.contains(bad) && !ask.rationale.contains(bad), "{lang:?} {bad}: {ask:?}");
        }
        let public = if lang == SupportLang::En {
            "public DNS servers answered"
        } else {
            "публічні DNS-сервери відповідали"
        };
        assert!(ask.rationale.contains(public), "{lang:?}: {}", ask.rationale);
    }
}

/// Review 0489 r1 f5: the lease class in the DNS counts line is "assigned (DHCP)", not "provider".
#[test]
fn the_dns_counts_line_calls_the_lease_class_assigned() {
    let rows = [(SupportLang::En, "assigned (DHCP) 0 of 4", "provider"), (SupportLang::Uk, "призначені (DHCP) — 0 з 4", "провайдер")];
    for (lang, want, bad) in rows {
        let line = i18n::dns_classes_line(lang, &dns_counts());
        assert!(line.contains(want) && !line.contains(bad), "{lang:?}: {line}");
    }
}

#[test]
fn an_ask_keeps_the_severity_and_the_reader_that_the_rules_gave() {
    for severity in [Severity::Critical, Severity::High, Severity::Medium, Severity::Info] {
        for target in AUDIENCES {
            let ask = words_of(&Ask { kind: AskKind::Dns, severity, target }, SupportLang::En);
            assert_eq!((ask.severity, ask.target), (severity, target));
        }
    }
}

#[test]
fn each_point_status_has_its_own_word() {
    let rows = [
        (Some(PointStatus::Good), "Good", "Добре"),
        (Some(PointStatus::Degraded), "Degraded", "Погіршено"),
        (Some(PointStatus::Poor), "Poor", "Погано"),
        (None, "no data", "немає даних"),
    ];
    for (status, en, uk) in rows {
        assert_eq!((status_word(status, SupportLang::En).as_str(), status_word(status, SupportLang::Uk).as_str()), (en, uk), "{status:?}");
    }
}

/// A one-path cable session with the evening findings of `codes`.
fn evening_pack(codes: &[&str], lang: SupportLang) -> SupportPack {
    let mut sv = mk_session("e1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.9, 0, None, None)], vec![]);
    sv.report.findings_msg = codes.iter().map(|c| Msg { code: (*c).into(), text: String::new(), args: BTreeMap::new() }).collect();
    let input = SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { lang, ..Default::default() })
}

#[test]
fn the_household_evening_surge_finding_comes_only_with_more_devices_in_the_evening() {
    for lang in [SupportLang::En, SupportLang::Uk] {
        let surge = i18n::finding_household_evening_surge(lang);
        let household = evening_pack(&["f_evening_speed", "f_lan_evening"], lang);
        assert!(household.findings.iter().any(|f| f == surge), "{lang:?}: {:?}", household.findings);
        assert!(!household.asks.iter().any(|a| a.code == "isp_evening_congestion"), "{lang:?}");
        let upstream = evening_pack(&["f_evening_rtt"], lang);
        assert!(!upstream.findings.iter().any(|f| f == surge), "{lang:?}: {:?}", upstream.findings);
        assert!(upstream.asks.iter().any(|a| a.code == "isp_evening_congestion"), "{lang:?}");
    }
}

/// A session with the paths `ifaces` and a healthy cable beside it, both on one network.
fn beside_a_healthy_cable(ifaces: Vec<IfaceReport>, eps: Vec<Episode>, same_network: bool) -> SupportPack {
    let up = mk_session("up", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.9, 0, None, None)], vec![]);
    let mut hit = mk_session("hit", "bedroom", None, 8.0, ifaces, eps);
    if !same_network {
        hit.network = NetworkFingerprint::default();
    }
    // The report counts one incident per group of overlapping episodes (stage `incidents`).
    let cause = hit.report.episodes.iter().max_by(|a, b| a.duration_s.total_cmp(&b.duration_s)).unwrap().cause;
    hit.report.network_incidents = 1;
    hit.report.incidents = BTreeMap::from([(cause.as_str().to_string(), 1)]);
    let sessions = [up, hit];
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts::default())
}

/// An episode `from_s..to_s` of `iface` that blames the line.
fn line_ep(iface: &str, role: IfaceRole, from_s: i64, to_s: i64) -> Episode {
    let start = DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::seconds(from_s);
    mk_ep(iface, role, start, to_s - from_s, PathState::IspDown, Verdict::LineProblem, IncidentOrigin::Network, false)
}

/// Task 0380: a one-path episode that overlaps two line outages is corrected by the cable beside
/// it. The report moves one count per episode; the ask counts the groups of the final episodes.
/// The ask applies and counts from that one list.
#[test]
fn an_ask_applies_and_counts_from_the_incidents_it_quotes_after_a_reconcile() {
    let radio = Episode { one_path: true, ..line_ep("wlo1", IfaceRole::Wifi, 640, 670) };
    let eps = vec![line_ep("eth0", IfaceRole::Ethernet, 600, 650), radio, line_ep("eth0", IfaceRole::Ethernet, 660, 800)];
    let ifaces =
        vec![mk_iface("eth0", IfaceRole::Ethernet, 99.9, 2, None, None), mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(-60.0), None)];
    let pack = beside_a_healthy_cable(ifaces, eps, true);
    let codes: Vec<&str> = pack.asks.iter().map(|a| a.code.as_str()).collect();
    let ask = pack.asks.iter().find(|a| a.code == "isp_check_access_line");
    let ask = ask.unwrap_or_else(|| panic!("the line outage has times but no ask: {codes:?} {:?}", pack.readiness));
    assert_eq!(ask.rationale, i18n::ask_isp_line_rat(SupportLang::En, 1, 1, false, OutagePaths::Every));
    assert_eq!(ask.evidence_timestamps.len(), 2, "{ask:?}");
    assert!(!pack.readiness.do_not_file_isp_line_ticket, "{:?}", pack.readiness);
}

/// Task 0375: a Wi-Fi `WanDown` beside a cable that stayed up. Without a router answer analyze
/// names no layer (`SinglePath`); with the proof of ADR 0010 it names one. Without the proof only
/// a cable on the same network says that Wi-Fi failed.
#[test]
fn a_wifi_outage_without_proof_beyond_the_router_beside_a_cable_is_wifi_only() {
    let rows = [
        ("no proof, same network", Verdict::SinglePath, true, true),
        ("no proof, unknown network", Verdict::SinglePath, false, false),
        ("proven, unknown network", Verdict::UpstreamProblem, false, false),
        // ADR 0010 rule 4: the cable on the same network disproves the layer.
        ("proven, same network", Verdict::UpstreamProblem, true, true),
    ];
    let got: Vec<(&str, bool)> = rows
        .iter()
        .map(|&(name, cause, same, _)| {
            let start = DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::hours(1);
            let ep = mk_ep("wlo1", IfaceRole::Wifi, start, 30, PathState::WanDown, cause, IncidentOrigin::Network, false);
            let ifaces = vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(-60.0), None)];
            let pack = beside_a_healthy_cable(ifaces, vec![Episode { one_path: true, ..ep }], same);
            (name, pack.readiness.do_not_file_isp_line_ticket)
        })
        .collect();
    let want: Vec<(&str, bool)> = rows.iter().map(|r| (r.0, r.3)).collect();
    assert_eq!(got, want, "(row, the pack says Wi-Fi-only)");
}

/// A one-path outage of `iface` in `state` that analyze named `cause`, 30 s from `h` hours after `t0`.
fn alone(iface: &str, role: IfaceRole, h: i64, state: PathState, cause: Verdict) -> Episode {
    let start = DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::hours(h);
    Episode { one_path: true, ..mk_ep(iface, role, start, 30, state, cause, IncidentOrigin::Network, false) }
}

/// A cable outage or a Wi-Fi outage of [`a_wifi_outage_is_no_wifi_only_fault_when_the_cable_failed_at_that_time`]:
/// its state and the cause analyze gave it.
type Outage = (PathState, Verdict);

/// Task 0388 (review 0375 r2 f1, 0388 r1 f1): three sessions on one network. Wi-Fi B fails at 1 h,
/// cable A fails then too or not; C stays up on Wi-Fi. A fails alone again at 3 h (a local outage).
/// The pack says Wi-Fi-only only when the cable stayed up while the Wi-Fi failed.
#[test]
fn a_wifi_outage_is_no_wifi_only_fault_when_the_cable_failed_at_that_time() {
    use PathState::{LanDown, WanDown};
    use Verdict::{SinglePath, UpstreamProblem};
    let pack = |wifi: Outage, cable_then: Option<Outage>, cable_later: Verdict| {
        let mut cable = vec![alone("eth0", IfaceRole::Ethernet, 3, WanDown, cable_later)];
        cable.extend(cable_then.map(|(state, cause)| alone("eth0", IfaceRole::Ethernet, 1, state, cause)));
        let on_wifi = |eps| vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, eps, Some(-60.0), None)];
        let sessions = [
            mk_session("a", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.9, 2, None, None)], cable),
            mk_session("b", "bedroom", None, 8.0, on_wifi(1), vec![alone("wlo1", IfaceRole::Wifi, 1, wifi.0, wifi.1)]),
            mk_session("c", "hall", None, 8.0, on_wifi(0), vec![]),
        ];
        let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
        build_pack(&input, &SupportOpts::default()).readiness.do_not_file_isp_line_ticket
    };
    let (unproven, lan, proven) = ((WanDown, SinglePath), (LanDown, SinglePath), (WanDown, UpstreamProblem));
    // Name, the Wi-Fi outage, the cable outage at that time, the cause of the cable outage at 3 h,
    // and whether the pack says Wi-Fi-only.
    let rows: [(&str, Outage, Option<Outage>, Verdict, bool); 9] = [
        ("internet down, not proven, on both", unproven, Some(unproven), SinglePath, false),
        ("internet down, not proven, cable up then", unproven, None, SinglePath, true),
        ("LAN down on both", lan, Some(lan), SinglePath, false),
        ("LAN down, cable up then", lan, None, SinglePath, true),
        // C corrects both proven outages (ADR 0010 rule 4): `wifi_problem` and `wired_problem`.
        ("internet down, proven, on both", proven, Some(proven), SinglePath, false),
        ("internet down, proven, cable up then", proven, None, SinglePath, true),
        // C corrects only the Wi-Fi outage; the cable outage keeps `single_path`.
        ("proven on Wi-Fi, cable LAN down not proven", proven, Some(lan), SinglePath, false),
        ("proven on Wi-Fi, cable internet down not proven", proven, Some(unproven), SinglePath, false),
        // A wired outage at another time does not undo the Wi-Fi-only outage at 1 h.
        ("proven on Wi-Fi, a proven cable outage only at 3 h", proven, None, UpstreamProblem, true),
    ];
    for (name, wifi, cable_then, cable_later, want) in rows {
        assert_eq!(pack(wifi, cable_then, cable_later), want, "{name}");
    }
}

/// Tasks 0169 item 1 and 0599: an ask lists at most 5 times. When its list is cut, the ask says so
/// ("the newest 5 of 8 times"), whichever ask it is and also when it has only line incidents; a
/// whole list has no such note.
#[test]
fn an_ask_says_how_many_of_its_times_it_lists() {
    use PathState::{Degraded, IspDown, LanDown, WanDown};
    type Outages = &'static [(i64, PathState, Verdict)];
    // (case, (outages, state, cause) one after the other, ask, times listed and in the evidence)
    let rows: [(&str, Outages, &str, usize, usize); 9] = [
        ("8 line, 1 upstream", &[(8, IspDown, Verdict::LineProblem), (1, WanDown, Verdict::UpstreamProblem)], ISP, 5, 8),
        ("5 line, 1 upstream", &[(5, IspDown, Verdict::LineProblem), (1, WanDown, Verdict::UpstreamProblem)], ISP, 5, 5),
        ("8 line alone", &[(8, IspDown, Verdict::LineProblem)], ISP, 5, 8),
        ("6 upstream alone", &[(6, WanDown, Verdict::UpstreamProblem)], ISP, 5, 6),
        ("4 upstream alone", &[(4, WanDown, Verdict::UpstreamProblem)], ISP, 4, 4),
        ("7 router", &[(7, LanDown, Verdict::RouterProblem)], "replace_or_inspect_router", 5, 7),
        ("5 router", &[(5, LanDown, Verdict::RouterProblem)], "replace_or_inspect_router", 5, 5),
        ("9 DNS", &[(9, Degraded, Verdict::Dns)], "dns_resolver_check", 5, 9),
        ("8 drops during speed tests", &[(8, WanDown, Verdict::LineProblem)], LOAD, 5, 8),
    ];
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    for (name, outages, code, listed, total) in rows {
        let kinds = outages.iter().flat_map(|&(n, state, cause)| (0..n).map(move |_| (state, cause)));
        let eps = (1..).zip(kinds).map(|(h, (state, cause))| {
            mk_ep("eth0", IfaceRole::Ethernet, t0 + Duration::hours(h), 30, state, cause, IncidentOrigin::Network, code == LOAD)
        });
        let ifaces = vec![
            mk_iface("eth0", IfaceRole::Ethernet, 98.5, 9, None, None),
            mk_iface("wlo1", IfaceRole::Wifi, 98.5, 9, Some(-52.0), Some(12.0)),
        ];
        let sv = mk_session("s1", "kitchen", None, 24.0, ifaces, eps.collect());
        // The outages of the ask come first, one each hour: the newest is hour `total`.
        let newest = (t0 + Duration::hours(total as i64)).format("%Y-%m-%d %H:%M:%S UTC").to_string();
        for lang in [SupportLang::En, SupportLang::Uk] {
            let opts = SupportOpts { audience: Audience::Isp, lang, ..Default::default() };
            let input = SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] };
            let pack = build_pack(&input, &opts);
            let ask = pack.asks.iter().find(|a| a.code == code).unwrap_or_else(|| panic!("{name}: no {code}: {:?}", pack.asks));
            assert_eq!(ask.evidence_timestamps.len(), listed, "{name} {lang:?}");
            assert!(ask.evidence_timestamps[0].starts_with(&newest), "{name} {lang:?}: {:?}", ask.evidence_timestamps);
            let (note, any_note) = match lang {
                SupportLang::En => {
                    (format!(" The list shows the newest {listed} of {total} times (one for each outage of each path)."), "The list shows")
                }
                SupportLang::Uk => (
                    format!(" У списку найновіші {listed} з {total} моментів часу (по одному на кожен збій кожного підключення)."),
                    "У списку",
                ),
            };
            let notes = ask.rationale.matches(any_note).count();
            assert_eq!(notes, usize::from(listed < total), "{name} {lang:?}: {ask:?}");
            assert!(notes == 0 || ask.rationale.ends_with(&note), "{name} {lang:?}: {ask:?}");
        }
    }
}

const ISP: &str = "isp_check_access_line";
const LOAD: &str = "sqm_or_bridge_mode";
