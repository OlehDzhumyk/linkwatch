//! A Wi-Fi outage blames Wi-Fi only when a cable was measured at that time and the gateway did
//! not answer over the radio (task 0298, Opus review 7 quality should-fix 4).

use super::*;
use crate::analyze::TrustLevel;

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
    assert_eq!(r.do_not_file_isp_line_ticket, r.suggested_audience == Some(Audience::Landlord), "{r:?}");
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

/// A point for the state table of task 0400: Wi-Fi only, or with its own cable. When it fails, the
/// outage is at 1 h; beside its own cable analyze named it `wifi_problem`.
pub(super) fn point(label: &str, level: TrustLevel, own_cable: bool, fails: bool) -> SessionResult {
    let cause = if own_cable { Verdict::WifiProblem } else { Verdict::SinglePath };
    let eps: Vec<Episode> = fails.then(|| alone_at_1h(cause)).into_iter().collect();
    let mut ifaces = vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, u32::from(fails), Some(-60.0), None)];
    if own_cable {
        ifaces.push(mk_iface("eth0", IfaceRole::Ethernet, 99.9, 0, None, None));
    }
    let mut s = mk_session(label, label, None, 8.0, ifaces, eps);
    s.report.observer_trust.level = level;
    s
}

fn alone_at_1h(cause: Verdict) -> Episode {
    let at = t0() + Duration::hours(1);
    mk_ep("wlo1", IfaceRole::Wifi, at, 30, PathState::LanDown, cause, IncidentOrigin::Network, false)
}

/// A point with only a cable that fails at 1 h (a network-caused outage).
fn cable_point(label: &str, level: TrustLevel) -> SessionResult {
    let at = t0() + Duration::hours(1);
    let ep = mk_ep("eth0", IfaceRole::Ethernet, at, 30, PathState::LanDown, Verdict::SinglePath, IncidentOrigin::Network, false);
    let mut s = mk_session(label, label, None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.9, 1, None, None)], vec![ep]);
    s.report.observer_trust.level = level;
    s
}

/// One row of the polluted-point table: name, sessions, compare (kind, detail) wants, pack answer.
type Row<'a> = (&'a str, Vec<SessionResult>, &'a [(&'a str, &'a str)], bool);

/// Tasks 0400 and 0412 (review 0399 r1 f1, f2; review 0400 r1 f2, f3): the comparison and the pack
/// give one answer, and a polluted observer, failed or up, neither confirms nor denies a fault: each
/// answer is the one without that observer. The detail of the comparison matches its kind. State
/// table: tasks/0412-polluted-point-neither-denies.md.
#[test]
fn compare_and_pack_agree_about_a_polluted_point() {
    use TrustLevel::{Clean, Polluted};
    let a = |fails| point("a", Clean, false, fails);
    let b = |level, fails| point("b", level, true, fails);
    let c = || point("c", Clean, false, false);
    let wifi_only = "all 2 active Wi-Fi observers failed on 5 GHz while a co-located wired path stayed online (AP / Wi-Fi radio issue)";
    let local_a = "only a failed while 1 other observer(s) stayed online (local Wi-Fi)";
    let not_confirmed = "only polluted observer(s) failed: not confirmed by a clean observer";
    let rows: [Row; 10] = [
        ("clean A fails alone", vec![a(true), b(Clean, false)], &[("local_only", local_a)], true),
        // Nothing to compare with: A has no clean second point.
        ("polluted B fails too, its own cable up", vec![a(true), b(Polluted, true)], &[], false),
        ("clean A and clean B fail", vec![a(true), b(Clean, true)], &[("wifi_only_outage", wifi_only)], true),
        ("only polluted B fails", vec![a(false), b(Polluted, true)], &[("not_confirmed", not_confirmed)], false),
        // Review 0400 r1 f2: B does not turn A's local fault into a partial overlap.
        ("three points, polluted B", vec![a(true), b(Polluted, true), c()], &[("local_only", local_a)], false),
        // Review 0400 r1 f3: D's cable confirms no line fault and does not deny A's Wi-Fi fault.
        (
            "clean A Wi-Fi fails, its cable up; polluted D cable fails",
            vec![point("a", Clean, true, true), cable_point("d", Polluted)],
            &[],
            true,
        ),
        (
            "only polluted points fail",
            vec![a(false), b(Polluted, true), cable_point("d", Polluted)],
            &[("not_confirmed", not_confirmed)],
            false,
        ),
        ("two polluted and one clean fail", vec![a(true), b(Polluted, true), cable_point("d", Polluted)], &[], false),
        // A polluted point that stayed up is no witness (0399).
        ("polluted B up", vec![a(true), b(Polluted, false)], &[], false),
        // One session alone is compared with nothing: its own cable speaks (0400).
        ("polluted B alone", vec![b(Polluted, true)], &[], true),
    ];
    for (name, sessions, want_cmp, want) in rows {
        let cmp = compare(sessions.clone(), &CompareOpts::default());
        let got: Vec<_> = cmp.correlated.iter().map(|c| (serde_json::to_value(&c.kind).unwrap(), c.detail.as_str())).collect();
        let want_cmp: Vec<_> = want_cmp.iter().map(|&(kind, detail)| (serde_json::Value::from(kind), detail)).collect();
        assert_eq!(got, want_cmp, "{name}");
        assert_eq!(blames_wifi_only(&isp_pack(&sessions)), want, "{name}");
    }
}

/// `point` with its own cable below the healthy limit, with no cable outage.
fn bad_cable(label: &str, level: TrustLevel, fails: bool) -> SessionResult {
    let mut s = point(label, level, true, fails);
    s.report.ifaces[1].availability_pct = 50.0;
    s
}

/// Task 0416 (review 0415 r1 f1, f2, rule M15): with 2+ sessions the cable of a polluted point
/// neither cancels a "Wi-Fi only" fault nor counts as the cable of a pack to the provider. The pack
/// still says that a cable was measured. State table: tasks/0416-pack-wired-healthy-polluted.md.
/// Task 0414: when only polluted points measured a cable, the words say so. Task 0436: the method
/// line too.
#[test]
fn the_cable_of_a_polluted_point_decides_nothing() {
    use TrustLevel::{Clean, Polluted};
    let a = || point("a", Clean, true, true);
    let c = || point("c", Clean, true, false);
    let wifi = |label, fails| point(label, Clean, false, fails);
    // Name, sessions, want the "Wi-Fi only" redirect, want the "only Wi-Fi for the ISP" warning.
    // With that warning, the cable of these rows is on polluted points only, and the words say it.
    let rows = [
        ("polluted B cable unhealthy, clean cables up", vec![a(), bad_cable("b", Polluted, false), c()], true, false),
        ("clean C cable unhealthy", vec![a(), bad_cable("c", Clean, false), point("b", Polluted, true, false)], false, false),
        // One session alone is compared with nothing: its cable speaks.
        ("polluted B alone, cable unhealthy", vec![bad_cable("b", Polluted, true)], false, false),
        ("every point polluted", vec![bad_cable("b", Polluted, true), bad_cable("d", Polluted, false)], false, true),
        ("only polluted B has a cable", vec![wifi("a", true), point("b", Polluted, true, false), wifi("c", false)], false, true),
        ("only clean B has a cable", vec![wifi("a", false), point("b", Clean, true, false), wifi("c", false)], false, false),
        ("every point polluted, healthy cables", vec![point("b", Polluted, true, true), point("d", Polluted, true, false)], false, true),
    ];
    // Name, redirect, warning, "wired tested" (as measured, also on a polluted host).
    let (got, want): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|(name, sessions, redirect, warns)| {
            let pack = isp_pack(&sessions);
            let warned = pack.readiness.warning_codes.iter().any(|c| c == "warn_wifi_only_for_isp");
            let says = |lines: &[String]| lines.iter().any(|l| l.contains("busy or faulty"));
            let words = (says(&pack.ruled_out.items), says(&pack.readiness.warnings));
            (
                (name, blames_wifi_only(&pack), warned, pack.ruled_out.wired_ethernet_tested, words),
                (name, redirect, warns, true, (warns, warns)),
            )
        })
        .unzip();
    assert_eq!(got, want);
}

/// Task 0414: the same words in Ukrainian.
#[test]
fn the_ukrainian_pack_says_that_the_cable_was_on_a_polluted_point() {
    let sessions = [
        point("a", TrustLevel::Clean, false, true),
        point("b", TrustLevel::Polluted, true, false),
        point("c", TrustLevel::Clean, false, false),
    ];
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    let pack = build_pack(&input, &SupportOpts { lang: SupportLang::Uk, ..Default::default() });
    let says = |lines: &[String]| lines.iter().any(|l| l.contains("перевантажен") && l.contains("несправн"));
    assert_eq!((says(&pack.ruled_out.items), says(&pack.readiness.warnings)), (true, true), "{pack:?}");
}

/// Task 0436 (review 0414 r1 f6): the method line says that the cable was on a busy or faulty point
/// only when no counted point had one, in both languages.
#[test]
fn the_method_line_says_that_the_cable_was_on_a_polluted_point() {
    use TrustLevel::{Clean, Polluted};
    let wifi = |label, level| point(label, level, false, false);
    let mixed = vec![wifi("a", Clean), point("b", Polluted, true, false), wifi("c", Clean)];
    let wired_only = vec![cable_point("b", Polluted), cable_point("d", Polluted)];
    let clean_cable = vec![wifi("a", Clean), point("b", Clean, true, false)];
    let no_cable = vec![wifi("b", Polluted), wifi("d", Polluted)];
    let rows = [
        (
            "only polluted B has a cable",
            mixed,
            Some("wired Ethernet (on a busy or faulty point) and Wi-Fi"),
            Some("Ethernet (на перевантаженій або несправній точці) та Wi-Fi"),
        ),
        (
            "every point polluted, cables only",
            wired_only,
            Some("at the router (on a busy or faulty point)."),
            Some("біля роутера (на перевантаженій або несправній точці)."),
        ),
        ("a clean cable", clean_cable, None, None),
        ("every point polluted, no cable", no_cable, None, None),
        ("no sessions", vec![], None, None),
    ];
    for (name, sessions, en, uk) in rows {
        let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
        for (lang, want, mark) in [(SupportLang::En, en, "busy or faulty"), (SupportLang::Uk, uk, "несправн")] {
            let line = build_pack(&input, &SupportOpts { lang, ..Default::default() }).methodology.remove(0);
            match want {
                Some(want) => assert!(line.contains(want), "{name}: {line}"),
                None => assert!(!line.contains(mark), "{name}: {line}"),
            }
        }
    }
}

/// A Wi-Fi-only point whose one path named a line fault at 1 h (`isp_down`, `line_problem`).
pub(super) fn line_point(label: &str, level: TrustLevel) -> SessionResult {
    let at = t0() + Duration::hours(1);
    let ep = mk_ep("wlo1", IfaceRole::Wifi, at, 30, PathState::IspDown, Verdict::LineProblem, IncidentOrigin::Network, false);
    let ifaces = vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(-60.0), None)];
    let mut s = mk_session(label, label, None, 8.0, ifaces, vec![Episode { one_path: true, ..ep }]);
    s.report.observer_trust.level = level;
    s
}

/// Task 0412 r1 f1 and task 0413 (rule M15): with 2+ sessions the pack counts no outage of a polluted
/// point, so its line fault asks the provider for nothing and the headline does not name the line; a
/// clean line fault beside it still does both.
#[test]
fn a_polluted_point_asks_the_provider_for_no_line_ticket() {
    use TrustLevel::{Clean, Polluted};
    let a = |fails| point("a", Clean, false, fails);
    let c = || point("c", Clean, false, false);
    let rows = [
        ("clean A fails, polluted B line fails, clean C up", vec![a(true), line_point("b", Polluted), c()], false),
        ("only polluted B line fails", vec![a(false), line_point("b", Polluted), c()], false),
        ("polluted B line and clean D line fail", vec![line_point("b", Polluted), line_point("d", Clean)], true),
        ("clean B line and clean D line fail", vec![line_point("b", Clean), line_point("d", Clean)], true),
        // One session alone is compared with nothing: its report stands.
        ("polluted B alone", vec![line_point("b", Polluted)], true),
    ];
    // Name, the line ask, the headline that names the line. All rows at once: one failure shows each.
    let (got, want): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|(name, sessions, want)| {
            let pack = isp_pack(&sessions);
            let ask = pack.asks.iter().any(|a| a.code == "isp_check_access_line");
            ((name, ask, pack.verdict_headline.contains("likely the line")), (name, want, want))
        })
        .unzip();
    assert_eq!(got, want);
}

/// `point` with the evening findings of `codes`.
fn with_findings(mut s: SessionResult, codes: &[&str]) -> SessionResult {
    s.report.findings_msg = codes.iter().map(|c| Msg { code: (*c).into(), text: String::new(), args: BTreeMap::new() }).collect();
    s
}

/// Task 0413 (rule M15): with 2+ sessions the evening findings of a polluted point neither cause nor
/// cancel the congestion ask, and make no household finding. A is a healthy cable unless said.
#[test]
fn a_polluted_point_neither_causes_nor_cancels_the_evening_ask() {
    use TrustLevel::{Clean, Polluted};
    let a = |codes: &[&str]| with_findings(cable(vec![]), codes);
    let b = |level, codes: &[&str]| with_findings(point("b", level, true, false), codes);
    let c = || point("c", Clean, false, false);
    let wifi_a = |codes: &[&str]| with_findings(point("a", Clean, false, false), codes);
    let (slow, devices) = (&["f_evening_rtt"][..], &["f_lan_evening"][..]);
    // Name, sessions, want the provider ask, want the household finding.
    let rows = [
        ("only polluted B is slow in the evening", vec![a(&[]), b(Polluted, slow), c()], false, false),
        ("clean A slow, polluted B sees more devices", vec![a(slow), b(Polluted, devices), c()], true, false),
        ("clean A slow, clean B sees more devices", vec![a(slow), b(Clean, devices), c()], false, true),
        // One session alone is compared with nothing: its report stands.
        ("polluted B alone", vec![b(Polluted, slow)], true, false),
        ("every point polluted", vec![b(Polluted, slow), b(Polluted, slow)], false, false),
        // Task 0415 (review 0413 r1 f4): the cable of a polluted point is no proof either.
        ("clean A Wi-Fi slow, only polluted B has a cable", vec![wifi_a(slow), b(Polluted, &[]), c()], false, false),
        ("clean A Wi-Fi slow, only clean B has a cable", vec![wifi_a(slow), b(Clean, &[]), c()], true, false),
        ("clean and polluted cable", vec![wifi_a(slow), b(Clean, &[]), point("d", Polluted, true, false)], true, false),
    ];
    let surge = i18n::finding_household_evening_surge(SupportLang::En);
    let (got, want): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|(name, sessions, ask, household)| {
            let pack = isp_pack(&sessions);
            let got_ask = pack.asks.iter().any(|a| a.code == "isp_evening_congestion");
            ((name, got_ask, pack.findings.iter().any(|f| f == surge)), (name, ask, household))
        })
        .unzip();
    assert_eq!(got, want);
}

/// A Wi-Fi-only point with 3 network line faults (`isp_down`, `line_problem`) at `hours` after `t0`.
fn line_point3(label: &str, level: TrustLevel, hours: [i64; 3]) -> SessionResult {
    let mut s = line_point(label, level);
    let ep = s.report.episodes[0].clone();
    s.report.episodes = hours
        .iter()
        .map(|h| Episode { start: t0() + Duration::hours(*h), end: t0() + Duration::hours(*h) + Duration::seconds(30), ..ep.clone() })
        .collect();
    s.report.ifaces[0].episodes = 3;
    s
}

/// Task 0489 (release quality review): the incident table, `incidents_total` and `listed` read the
/// counted sessions only (`pack_rules::counted_episodes`, rule M15), as the headline does. So no
/// polluted point gives the provider a row, in any format. State table: tasks/0489.
#[test]
fn the_incident_table_lists_the_counted_sessions_only() {
    use TrustLevel::{Clean, Polluted};
    let stamp = |h: i64| incident_rows::fmt_utc(t0() + Duration::hours(h));
    let b = |level| line_point3("b", level, [2, 3, 4]);
    // Name, sessions, the hours of the rows the pack lists, newest first.
    let rows: [(&str, Vec<SessionResult>, &[i64]); 5] = [
        ("all points polluted", vec![point("a", Polluted, false, false), b(Polluted)], &[]),
        ("clean A up, polluted B down", vec![point("a", Clean, false, false), b(Polluted)], &[]),
        ("clean A down, polluted B down", vec![point("a", Clean, false, true), b(Polluted)], &[1]),
        ("clean A up, clean B down", vec![point("a", Clean, false, false), b(Clean)], &[4, 3, 2]),
        // One session alone is compared with nothing: its rows stand.
        ("polluted B alone", vec![b(Polluted)], &[4, 3, 2]),
    ];
    for (name, sessions, hours) in rows {
        let pack = isp_pack(&sessions);
        let got: Vec<_> = pack.incidents.iter().map(|r| r.start_utc.clone()).collect();
        let want: Vec<_> = hours.iter().map(|h| stamp(*h)).collect();
        assert_eq!((got, pack.incidents_total as usize, pack.listed.len()), (want.clone(), hours.len(), hours.len()), "{name}");
        let json = serde_json::to_string(&pack).unwrap();
        for (format, out) in [("text", &pack.short_text), ("md", &render_markdown(&pack)), ("html", &render_html(&pack)), ("json", &json)] {
            for h in [2, 3, 4].into_iter().filter(|h| !hours.contains(h)) {
                assert!(!out.contains(&stamp(h)), "{name}: {format} lists the polluted outage at {h} h");
            }
        }
    }
    let all_polluted = isp_pack(&[point("a", Polluted, false, false), b(Polluted)]);
    assert_eq!(all_polluted.verdict_headline, "Every measuring point was busy or faulty, so no point can confirm a network fault.");
}
