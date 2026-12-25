//! Tests of `compare`.
use super::*;
use crate::analyze::{BandStats, Episode, IfaceReport, Report, TrustLevel};
use crate::model::IfaceRole;
use crate::model::{IncidentOrigin, PathState, Verdict};
use chrono::Duration;
use std::net::Ipv4Addr;

fn mk_fp(gw_mac: Option<&str>, bssid: Option<&str>, subnet: Option<&str>) -> NetworkFingerprint {
    NetworkFingerprint {
        gateway_ip: Some(Ipv4Addr::new(192, 168, 0, 1)),
        gateway_mac: gw_mac.map(String::from),
        subnet: subnet.map(String::from),
        bssids: bssid.into_iter().map(String::from).collect(),
        isp_hop: Some(Ipv4Addr::new(198, 51, 100, 1)),
    }
}

/// Task 0648: a MAC that names no router says nothing: two homes with it are never `same` and never
/// `different` by it. The other facts decide as when the MAC is unknown.
#[test]
fn a_mac_that_names_no_router_is_missing() {
    use NetworkMatch::{Different, Likely, Same, Unknown};
    const HIDDEN: &str = "02:00:00:00:00:00";
    const REAL: &str = "00:00:5e:00:53:01";
    const LOCAL: &str = "02:11:22:33:44:55";
    let only = |mac: &str| NetworkFingerprint { gateway_mac: Some(mac.into()), ..Default::default() };
    let missing = [HIDDEN, "00:00:00:00:00:00", "ff:ff:ff:ff:ff:ff", "01:00:5e:00:00:01", "", "   ", "02-00-00-00-00-00"];
    for mac in missing {
        for other in missing.into_iter().chain([REAL, LOCAL]) {
            assert_eq!(match_networks(&only(mac), &only(other)).0, Unknown, "{mac:?} and {other:?}");
            assert_eq!(match_networks(&only(other), &only(mac)).0, Unknown, "{other:?} and {mac:?}");
        }
        let home = |net| mk_fp(Some(mac), None, Some(net));
        assert_eq!(match_networks(&home("192.0.2.0/24"), &home("198.51.100.0/24")).0, Different, "the subnets decide: {mac:?}");
        assert_eq!(match_networks(&home("192.0.2.0/24"), &home("192.0.2.0/24")).0, Likely, "never more than likely: {mac:?}");
        let ap = |ap: &str| NetworkFingerprint { bssids: vec![ap.into()], ..Default::default() };
        assert_eq!(match_networks(&ap(mac), &ap(mac)).0, Unknown, "a BSSID that names no access point: {mac:?}");
    }
    for mac in [REAL, LOCAL] {
        assert_eq!(match_networks(&only(mac), &only(mac)).0, Same, "{mac}");
        assert_eq!(match_networks(&only(mac), &only(&mac.to_uppercase().replace(':', "-"))).0, Same, "{mac}, another form");
    }
    assert_eq!(match_networks(&only(REAL), &only(LOCAL)).0, Different);
}

fn mk_session(
    label: &str,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    band: &str,
    avail: f64,
    eps: Vec<Episode>,
    fp: NetworkFingerprint,
) -> SessionResult {
    SessionResult {
        id: label.into(),
        label: label.into(),
        meta: None,
        network: fp,
        clock_synced: Some(true),
        clock_jumps: 0,
        gaps: vec![],
        report: Report {
            from: Some(from),
            to: Some(to),
            hours: (to - from).num_seconds() as f64 / 3600.0,
            ifaces: vec![IfaceReport {
                iface: "wlo1".into(),
                role: Some(IfaceRole::Wifi),
                ticks: 3600,
                availability_pct: avail,
                episodes: eps.iter().filter(|e| e.origin != IncidentOrigin::Observer).count() as u32,
                bands: vec![BandStats { band: band.into(), ticks: 3600, availability_pct: avail, ..Default::default() }],
                ..Default::default()
            }],
            episodes: eps,
            ..Default::default()
        },
    }
}

fn mk_ep(start: DateTime<Utc>, secs: i64, origin: IncidentOrigin, band: Option<&str>) -> Episode {
    Episode {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        start,
        end: start + Duration::seconds(secs),
        duration_s: secs as f64,
        ticks: secs as u32,
        state: PathState::LanDown,
        onset_state: PathState::LanDown,
        cause: Verdict::SinglePath,
        origin,
        band: band.map(String::from),
        speedtest_active: false,
        context: vec![],
        context_msg: vec![],
        finding: crate::analyze::attribution::Finding::network(),
        one_path: false,
        part_proven: false,
    }
}

/// Task 0700 f1: the finding is "confirmed" only when each pair is `Same`. Else it says "probably", with
/// the reason of the weakest pair, for each order of the sessions.
#[test]
fn only_pairs_that_are_all_the_same_confirm_the_network() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let net = Some("192.168.0.0/24");
    let real = || mk_fp(Some("02:11:22:33:44:55"), None, net);
    let hidden = || mk_fp(Some("02:00:00:00:00:00"), None, net);
    let no_hop = || NetworkFingerprint { isp_hop: None, ..hidden() };
    let other = || mk_fp(Some("00:00:5e:00:53:01"), None, net);
    let nothing = NetworkFingerprint::default;
    let (mac, hop, ip) = (
        "same gateway MAC (02:11:22:33:44:55)",
        "same gateway IP, subnet and ISP hop (gateway MAC unknown)",
        "same gateway IP, subnet (gateway MAC unknown)",
    );
    let confirmed = |n: usize, why: &str| Some(("cf_same_net", format!("Network match confirmed across all {n} sessions ({why}).")));
    let probably = |n: usize, why: &str| {
        let text = format!(
            "All {n} sessions are probably from the same network, but the router MAC is not known in at least one of them ({why})."
        );
        Some(("cf_likely_net", text))
    };
    let different = "Warning: sessions may be from DIFFERENT networks (";
    let rows = [
        ("all the same", vec![real(), real(), real()], confirmed(3, mac)),
        ("two real MACs, then the placeholder", vec![real(), real(), hidden()], probably(3, hop)),
        ("the placeholder first", vec![hidden(), real(), real()], probably(3, hop)),
        ("all likely", vec![hidden(), hidden()], probably(2, hop)),
        ("the weaker of two likely reasons", vec![real(), hidden(), no_hop()], probably(3, ip)),
        ("the weaker reason first", vec![no_hop(), hidden(), real()], probably(3, ip)),
        ("one pair is unknown: no text", vec![real(), real(), nothing()], None),
        ("one pair is different", vec![real(), hidden(), other()], Some(("cf_diff_net", different.into()))),
    ];
    for (case, prints, want) in rows {
        let session = |(i, fp)| mk_session(&format!("s{i}"), t0, t0 + Duration::hours(1), "5 GHz", 100.0, vec![], fp);
        let rep = compare(prints.into_iter().enumerate().map(session).collect(), &CompareOpts::default());
        let got = rep.findings_msg.iter().find(|m| m.code.ends_with("_net"));
        assert_eq!(got.map(|m| m.code.as_str()), want.as_ref().map(|w| w.0), "{case}");
        let (got, want) = (got.map_or("", |m| &m.text), want.map_or(String::new(), |w| w.1));
        assert!(if want == different { got.starts_with(different) } else { got == want }, "{case}: {got}");
    }
}

#[test]
fn fs_a18_fingerprint_matching() {
    let a = mk_fp(Some("02:00:00:00:00:04"), Some("02:00:00:00:00:10"), Some("192.168.0.0/24"));
    let b = mk_fp(Some("02:00:00:00:00:04"), Some("02:00:00:00:00:11"), Some("192.168.0.0/24"));
    assert_eq!(match_networks(&a, &b).0, NetworkMatch::Same);

    let c = mk_fp(None, Some("02:00:00:00:00:10"), Some("192.168.0.0/24"));
    assert_eq!(match_networks(&a, &c).0, NetworkMatch::Same);

    let d = mk_fp(Some("02:00:00:00:00:99"), Some("02:00:00:00:00:98"), Some("192.168.0.0/24"));
    assert_eq!(match_networks(&a, &d).0, NetworkMatch::Different);

    let e = mk_fp(None, None, Some("192.168.0.0/24"));
    let f = mk_fp(None, None, Some("192.168.0.0/24"));
    assert_eq!(match_networks(&e, &f).0, NetworkMatch::Likely);
}

#[test]
fn concurrent_shared_vs_local_and_observer_excluded() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let t1 = t0 + Duration::hours(2);
    let fp = mk_fp(Some("02:00:00:00:00:04"), None, Some("192.168.0.0/24"));

    // Shared outage at +600s with 1.5s clock offset (within default 2.0s tolerance).
    // Local-only outage on R4 at +1200s. Observer fault on R1 at +2400s (ignored).
    let s1 = mk_session(
        "B1/F1/R1",
        t0,
        t1,
        "5 GHz",
        99.8,
        vec![
            mk_ep(t0 + Duration::seconds(600), 10, IncidentOrigin::Network, Some("5 GHz")),
            mk_ep(t0 + Duration::seconds(2400), 6, IncidentOrigin::Observer, Some("5 GHz")),
        ],
        fp.clone(),
    );
    let s2 = mk_session(
        "B1/F2/R4",
        t0,
        t1,
        "5 GHz",
        98.5,
        vec![
            mk_ep(t0 + Duration::milliseconds(601_500), 10, IncidentOrigin::Network, Some("5 GHz")),
            mk_ep(t0 + Duration::seconds(1200), 15, IncidentOrigin::Network, Some("5 GHz")),
        ],
        fp,
    );
    let rep = compare(vec![s1, s2], &CompareOpts::default());
    assert!(rep.overlap_hours > 1.9);
    assert_eq!(rep.correlated.len(), 2, "{:#?}", rep.correlated);
    assert_eq!(rep.correlated[0].kind, CorrelatedKind::SharedOutage);
    assert_eq!(rep.correlated[1].kind, CorrelatedKind::LocalOnly);
    assert_eq!(rep.correlated[1].affected, vec!["B1/F2/R4".to_string()]);
}

#[test]
fn fs_b12_sequential_comparison_and_unsynced_clock_warning() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let fp = mk_fp(Some("02:00:00:00:00:04"), None, Some("192.168.0.0/24"));
    let mut s1 = mk_session("2.4 GHz night", t0, t0 + Duration::hours(8), "2.4 GHz", 97.5, vec![], fp.clone());
    s1.clock_synced = Some(false);
    let s2 = mk_session("5 GHz night", t0 + Duration::hours(24), t0 + Duration::hours(32), "5 GHz", 99.9, vec![], fp);
    let rep = compare(vec![s1, s2], &CompareOpts::default());
    assert_eq!(rep.overlap_hours, 0.0);
    assert!(!rep.clock_warnings.is_empty());
    assert!(rep.findings.iter().any(|f| f.contains("Best vs worst")));
}

#[test]
fn wifi_only_outage_not_labeled_shared_and_gapped_observer_excluded() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let t1 = t0 + Duration::hours(2);
    let fp = mk_fp(Some("02:00:00:00:00:04"), None, Some("192.168.0.0/24"));

    // Observer A (dual-interface: wired stayed up -> Verdict::WifiProblem) + Observer B (single Wi-Fi)
    // both fail on 5 GHz at +600s -> WifiOnlyOutage, NOT SharedOutage.
    let mut ep_a = mk_ep(t0 + Duration::seconds(600), 10, IncidentOrigin::Network, Some("5 GHz"));
    ep_a.cause = Verdict::WifiProblem;
    let ep_a_local = mk_ep(t0 + Duration::seconds(1900), 10, IncidentOrigin::Network, Some("5 GHz"));
    let ep_b = mk_ep(t0 + Duration::seconds(601), 10, IncidentOrigin::Network, Some("5 GHz"));

    let s1 = mk_session("obs|A\nlab", t0, t1, "5 GHz", 99.0, vec![ep_a, ep_a_local], fp.clone());
    let mut s2 = mk_session("obs-B", t0, t1, "5 GHz", 99.5, vec![ep_b], fp);
    // Observer B had a monitor/suspend gap covering [t0 + 1800, t0 + 2100]: must not count as active at +1900.
    s2.gaps.push((t0 + Duration::seconds(1800), t0 + Duration::seconds(2100)));

    let rep = compare(vec![s1, s2], &CompareOpts::default());
    assert_eq!(rep.correlated.len(), 1, "{:#?}", rep.correlated);
    assert_eq!(rep.correlated[0].kind, CorrelatedKind::WifiOnlyOutage);
    assert!(rep.findings.iter().any(|f| f.contains("Wi-Fi-only outage")));

    let md = to_markdown(&rep);
    assert!(md.contains("obs\\|A lab"), "table cell should escape pipe and newline:\n{md}");
}

/// Sessions A (98 %), B (no measured time), C (90 %): Markdown says "no data" for B, also for its
/// hours, but prints its observer incidents; best/worst skips B.
#[test]
fn unmeasured_session_shows_no_data_and_is_never_best_or_worst() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let fp = mk_fp(Some("02:00:00:00:00:04"), None, Some("198.51.100.0/24"));
    let a = mk_session("A", t0, t0 + Duration::hours(8), "5 GHz", 98.0, vec![], fp.clone());
    let mut b = mk_session("B", t0, t0 + Duration::hours(8), "5 GHz", 0.0, vec![], fp.clone());
    b.report.ifaces[0].ticks = 0;
    b.report.observer_incidents = 3;
    let rep = compare(vec![a.clone(), b.clone()], &CompareOpts::default());
    assert!(rep.sessions[0].measured && !rep.sessions[1].measured);
    assert!(!rep.findings.iter().any(|f| f.contains("Best vs worst")), "one measured point: nothing to compare: {:?}", rep.findings);
    let md = to_markdown(&rep);
    let row_b = md.lines().find(|l| l.starts_with("| B |")).unwrap();
    assert!(!row_b.contains("0.00%"), "{row_b}");
    let cells: Vec<&str> = row_b.split('|').map(str::trim).collect();
    assert_eq!((cells[4], cells[12]), ("no data", "3"), "hours, observer: {row_b}");
    assert_eq!(row_b.matches("no data").count(), 4, "{row_b}");
    assert!(md.lines().find(|l| l.starts_with("| A |")).unwrap().contains("98.00%"));

    // With a second measured point the finding names A (best) and C (worst), never B.
    let c = mk_session("C", t0, t0 + Duration::hours(8), "2.4 GHz", 90.0, vec![], fp);
    let rep = compare(vec![a, b, c], &CompareOpts::default());
    let line = rep.findings.iter().find(|f| f.contains("Best vs worst")).expect("finding");
    assert!(line.contains("A (98.00%") && line.contains("C (90.00%"), "{line}");
}

/// Two sessions with a time span and no tick with probes: no row has numbers, no best/worst line.
#[test]
fn compare_of_two_sessions_without_ticks_has_no_numbers_and_no_best_worst() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let fp = mk_fp(Some("02:00:00:00:00:04"), None, Some("198.51.100.0/24"));
    let mut sessions = vec![
        mk_session("A", t0, t0 + Duration::hours(8), "5 GHz", 0.0, vec![], fp.clone()),
        mk_session("B", t0, t0 + Duration::hours(8), "5 GHz", 0.0, vec![], fp),
    ];
    for s in &mut sessions {
        s.report.ifaces[0].ticks = 0;
    }
    let rep = compare(sessions, &CompareOpts::default());
    assert!(rep.sessions.iter().all(|r| !r.measured && r.hours > 0.0));
    assert!(!rep.findings.iter().any(|f| f.contains("Best vs worst")), "{:?}", rep.findings);
    assert!(!to_markdown(&rep).contains("0.00%"));
    assert!(serde_json::to_value(&rep.sessions[0]).unwrap()["measured"] == false, "the browser reads `measured`");
}

/// Task 0300 rows: a layer that one Wi-Fi path named alone, beside a concurrent session that
/// stayed up (ADR 0010). (state, cause, one path, same network, trust of the failed session, trust
/// of the session that stayed up, cause after). M15 (tasks 0222 r1 f2, 0399): a polluted session is
/// no witness in either direction, so it changes no cause.
#[test]
fn a_concurrent_session_that_stayed_up_disproves_a_layer_of_one_path() {
    use PathState::{DnsDown, IspDown, WanDown};
    use Verdict::{Dns, InternetProblem, LineProblem, UpstreamProblem, WifiProblem};
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    use TrustLevel::{Caution, Clean, Polluted};
    let rows = [
        (IspDown, LineProblem, true, true, Clean, Clean, WifiProblem),
        (WanDown, InternetProblem, true, true, Clean, Clean, WifiProblem),
        (WanDown, UpstreamProblem, true, true, Caution, Clean, WifiProblem),
        (IspDown, LineProblem, true, true, Clean, Caution, WifiProblem),
        // `dns_down` proves that the radio carried traffic: no Wi-Fi fault.
        (DnsDown, Dns, true, true, Clean, Clean, Dns),
        // A layer that two paths of the session proved together stays.
        (IspDown, LineProblem, false, true, Clean, Clean, LineProblem),
        // `Unknown` network match: the other session proves nothing.
        (IspDown, LineProblem, true, false, Clean, Clean, LineProblem),
        // Only a polluted observer saw it.
        (IspDown, LineProblem, true, true, Polluted, Clean, LineProblem),
        // The point that stayed up is polluted: it cannot deny the failure.
        (IspDown, LineProblem, true, true, Clean, Polluted, LineProblem),
        (IspDown, LineProblem, true, true, Caution, Polluted, LineProblem),
        (IspDown, LineProblem, true, true, Polluted, Polluted, LineProblem),
    ];
    for (state, cause, one_path, same, level, up_level, want) in rows {
        let fp = if same { mk_fp(Some("00:00:5e:00:53:04"), None, Some("192.0.2.0/24")) } else { NetworkFingerprint::default() };
        let ep = Episode {
            state,
            onset_state: state,
            cause,
            one_path,
            ..mk_ep(t0 + Duration::seconds(600), 120, IncidentOrigin::Network, None)
        };
        let mut up = mk_session("up", t0, t0 + Duration::hours(2), "5 GHz", 100.0, vec![], fp.clone());
        up.report.observer_trust.level = up_level;
        let mut hit = mk_session("hit", t0, t0 + Duration::hours(2), "5 GHz", 99.0, vec![ep], fp);
        hit.report.observer_trust.level = level;
        let sessions = [up, hit];
        let c = compare(sessions.to_vec(), &CompareOpts::default());
        assert_eq!(c.network_matches[0].match_kind == NetworkMatch::Same, same, "{cause:?}");
        let fixed = one_path::reconcile(&sessions, &c);
        let report = &fixed.as_deref().unwrap_or(&sessions)[1].report;
        assert_eq!(report.episodes[0].cause, want, "{state:?} {cause:?} one path {one_path} same network {same}, up {up_level:?}");
        assert_eq!(fixed.is_some(), want != cause, "{cause:?}: changed only when the cause changes");
    }
}

/// Task 0613: a session corrects a one-path layer only when it stayed up during that episode. Each
/// row: the outages of the session `b` with an unclear cause (from, to), a third session that stayed
/// up, and the causes of the two episodes of `hit` (600 to 660 s and 661 to 7200 s, one incident).
#[test]
fn a_session_that_did_not_stay_up_corrects_no_layer_of_one_path() {
    use Verdict::{LineProblem, WifiProblem};
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let fp = mk_fp(Some("00:00:5e:00:53:04"), None, Some("192.0.2.0/24"));
    let at = |label: &str, eps| mk_session(label, t0, t0 + Duration::hours(2), "5 GHz", 99.0, eps, fp.clone());
    let ep = |from, to| mk_ep(t0 + Duration::seconds(from), to - from, IncidentOrigin::Network, None);
    let line = |from, to| Episode {
        state: PathState::IspDown,
        onset_state: PathState::IspDown,
        cause: LineProblem,
        one_path: true,
        ..ep(from, to)
    };
    let rows = [
        ("unclear for all of the incident", vec![(600, 7200)], false, [LineProblem, LineProblem]),
        // B is up for 98 % of the incident, but not during the first episode.
        ("unclear for the first episode", vec![(600, 660)], false, [LineProblem, WifiProblem]),
        ("5 s unclear in the second episode", vec![(3000, 3005)], false, [WifiProblem, WifiProblem]),
        ("a third session stayed up", vec![(600, 7200)], true, [WifiProblem, WifiProblem]),
        // Review 0613 r1 f2: 1 s inside the first episode (60 s) costs 1 s, not 5 s; 6 s is the limit.
        ("1 s in the first episode", vec![(630, 631)], false, [WifiProblem, WifiProblem]),
        ("6 s in the first episode", vec![(630, 636)], false, [WifiProblem, WifiProblem]),
        ("7 s in the first episode", vec![(630, 637)], false, [LineProblem, WifiProblem]),
    ];
    let mut wrong = Vec::new();
    for (case, unclear, third, want) in rows {
        let mut b = at("b", unclear.into_iter().map(|(from, to)| ep(from, to)).collect());
        for e in &mut b.report.episodes {
            e.finding.attribution = crate::analyze::attribution::Attribution::Inconclusive;
        }
        let mut sessions = vec![at("hit", vec![line(600, 660), line(661, 7200)]), b];
        if third {
            sessions.push(at("c", vec![]));
        }
        for order in ["as listed", "reversed"] {
            let c = compare(sessions.clone(), &CompareOpts::default());
            let fixed = one_path::reconcile(&sessions, &c).unwrap_or_else(|| sessions.clone());
            let hit = fixed.iter().find(|s| s.label == "hit").unwrap();
            let causes: Vec<_> = hit.report.episodes.iter().map(|e| e.cause).collect();
            if causes != want {
                wrong.push(format!("{case} ({order}): got {causes:?}, want {want:?}"));
            }
            sessions.reverse();
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Review 0613 r1 f2, its sequence: a one-path `line_problem` of 20 s beside a cable with 1 s of host
/// fault in the middle. The cable proves that the line worked.
#[test]
fn a_host_blip_of_one_second_keeps_the_proof_of_a_cable() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let fp = mk_fp(Some("00:00:5e:00:53:04"), None, Some("192.0.2.0/24"));
    let at = |from, secs, origin| mk_ep(t0 + Duration::seconds(from), secs, origin, None);
    let (state, cause) = (PathState::IspDown, Verdict::LineProblem);
    let hit = Episode { state, onset_state: state, cause, one_path: true, ..at(600, 20, IncidentOrigin::Network) };
    let blip = Episode { role: IfaceRole::Ethernet, ..at(610, 1, IncidentOrigin::Observer) };
    let mut cable = mk_session("cable", t0, t0 + Duration::hours(2), "-", 100.0, vec![blip], fp.clone());
    cable.report.ifaces[0].role = Some(IfaceRole::Ethernet);
    let mut sessions = vec![mk_session("hit", t0, t0 + Duration::hours(2), "5 GHz", 99.0, vec![hit], fp), cable];
    for order in ["as listed", "reversed"] {
        let c = compare(sessions.clone(), &CompareOpts::default());
        let fixed = one_path::reconcile(&sessions, &c).expect(order);
        assert_eq!(fixed.iter().find(|s| s.label == "hit").unwrap().report.episodes[0].cause, Verdict::WifiProblem, "{order}");
        sessions.reverse();
    }
}

/// Task 0622 (review 0613 r3 f1): one path that is itself proven up for 90 % of the episode is a witness,
/// also when another path of its point failed and the comparison has no row. `hit` has a one-path
/// `line_problem` from 600 to 700 s. Each row: what the Wi-Fi and the cable of `b` did.
#[test]
fn one_path_that_stayed_up_corrects_a_layer_of_one_path_without_a_row() {
    use Verdict::{LineProblem, WifiProblem};
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let time = |(from, to): (i64, i64)| (t0 + Duration::seconds(from), t0 + Duration::seconds(to));
    let fp = mk_fp(Some("00:00:5e:00:53:04"), None, Some("192.0.2.0/24"));
    let at = |label: &str, eps| mk_session(label, t0, t0 + Duration::hours(2), "5 GHz", 99.0, eps, fp.clone());
    let ep = |(from, to)| mk_ep(t0 + Duration::seconds(from), to - from, IncidentOrigin::Observer, None);
    let state = PathState::IspDown;
    let line = Episode { state, onset_state: state, cause: LineProblem, one_path: true, origin: IncidentOrigin::Network, ..ep((600, 700)) };
    const ALL: (i64, i64) = (600, 700);
    // Case, outages of the Wi-Fi, outages of the cable, the cable without a measurement, polluted, cause.
    type Row = (&'static str, &'static [(i64, i64)], &'static [(i64, i64)], &'static [(i64, i64)], bool, Verdict);
    let rows: [Row; 9] = [
        ("the cable up", &[ALL], &[], &[], false, WifiProblem),
        ("the cable up, both paths up", &[], &[], &[], false, WifiProblem),
        ("the cable down for 8 s", &[ALL], &[(640, 648)], &[], false, WifiProblem),
        ("the cable down for 12 s", &[ALL], &[(640, 652)], &[], false, LineProblem),
        ("the cable without a link for all of it", &[ALL], &[], &[ALL], false, LineProblem),
        ("the cable without a link for 12 s", &[ALL], &[], &[(640, 652)], false, LineProblem),
        ("the cable down for 6 s and without a link for 6 s", &[ALL], &[(620, 626)], &[(640, 646)], false, LineProblem),
        ("the Wi-Fi up, the cable without a link", &[], &[], &[ALL], false, WifiProblem),
        ("the cable of a polluted point", &[ALL], &[], &[], true, LineProblem),
    ];
    let mut wrong = Vec::new();
    for (case, wifi, cable, blank, polluted, want) in rows {
        let cable_ep = |&span| Episode { iface: "eth0".into(), role: IfaceRole::Ethernet, ..ep(span) };
        let mut b = at("b", wifi.iter().map(|&span| ep(span)).chain(cable.iter().map(cable_ep)).collect());
        let path = IfaceReport {
            iface: "eth0".into(),
            role: Some(IfaceRole::Ethernet),
            ticks: 7200,
            not_measured: blank.iter().copied().map(time).collect(),
            ..Default::default()
        };
        b.report.ifaces.push(path);
        b.report.observer_trust.level = if polluted { TrustLevel::Polluted } else { TrustLevel::Clean };
        let mut sessions = vec![at("hit", vec![line.clone()]), b];
        for order in ["as listed", "reversed"] {
            let fixed = one_path::reconcile(&sessions, &compare(sessions.clone(), &CompareOpts::default()));
            let all = fixed.as_ref().unwrap_or(&sessions);
            let hit = all.iter().find(|s| s.label == "hit").unwrap();
            let got = hit.report.episodes[0].cause;
            if got != want {
                wrong.push(format!("{case} ({order}): got {got:?}, want {want:?}"));
            }
            assert_eq!(fixed.is_some(), got != LineProblem, "{case} ({order}): changed only when the cause changes");
            sessions.reverse();
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Review 0622 r1 f2 and f3: a cable that had a part of the same incident, or no tick in it, corrects
/// nothing. `hit` has a one-path `line_problem` from 600 to 700 s; the cable of `b` is up for the rest.
#[test]
fn a_cable_that_failed_with_the_network_or_had_no_tick_corrects_nothing() {
    use IncidentOrigin::{Network, Observer};
    use Verdict::{LineProblem, WifiProblem};
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let fp = mk_fp(Some("00:00:5e:00:53:04"), None, Some("192.0.2.0/24"));
    let at = |label: &str, eps| mk_session(label, t0, t0 + Duration::hours(2), "5 GHz", 99.0, eps, fp.clone());
    let state = PathState::IspDown;
    let isp_down =
        |(from, to), origin| Episode { state, onset_state: state, ..mk_ep(t0 + Duration::seconds(from), to - from, origin, None) };
    let line = Episode { cause: LineProblem, one_path: true, ..isp_down((600, 700), Network) };
    // Case, outage of the cable and its origin, tick of the cable in s, cause, a row of both points.
    let rows = [
        ("8 s of the network", (640, 648), Network, 1.0, LineProblem, true),
        ("8 s of the host", (640, 648), Observer, 1.0, WifiProblem, false),
        // The clock tolerance of 2 s joins the two outages in one row.
        ("the network, 2 s before", (590, 598), Network, 1.0, LineProblem, true),
        ("the network, 2 s after", (702, 710), Network, 1.0, LineProblem, true),
        ("the network, 3 s before", (589, 597), Network, 1.0, WifiProblem, false),
        ("the network, 3 s after", (703, 711), Network, 1.0, WifiProblem, false),
        ("a tick each 100 s", (100, 101), Observer, 100.0, WifiProblem, false),
        ("a tick each 101 s", (100, 101), Observer, 101.0, LineProblem, false),
    ];
    let mut wrong = Vec::new();
    for (case, span, origin, tick_s, want, one_row) in rows {
        let mut b = at("b", vec![Episode { role: IfaceRole::Ethernet, ..isp_down(span, origin) }]);
        b.report.ifaces[0].role = Some(IfaceRole::Ethernet);
        b.report.tick_s = tick_s;
        let mut sessions = vec![at("hit", vec![line.clone()]), b];
        for order in ["as listed", "reversed"] {
            let c = compare(sessions.clone(), &CompareOpts::default());
            assert_eq!(c.correlated.iter().any(|row| row.affected.len() == 2), one_row, "{case} ({order}): {:?}", c.correlated);
            let fixed = one_path::reconcile(&sessions, &c).unwrap_or_else(|| sessions.clone());
            let got = fixed.iter().find(|s| s.label == "hit").unwrap().report.episodes[0].cause;
            if got != want {
                wrong.push(format!("{case} ({order}): got {got:?}, want {want:?}"));
            }
            sessions.reverse();
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Review 0300 R3: inside an incident that a concurrent session disproves, a one-path episode
/// that the host explains (or our own speed test provoked) is no network incident. It keeps its
/// cause and never becomes a Wi-Fi fault or a Wi-Fi incident.
#[test]
fn an_episode_the_host_explains_stays_out_of_the_one_path_correction() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let fp = mk_fp(Some("00:00:5e:00:53:04"), None, Some("192.0.2.0/24"));
    let at = t0 + Duration::seconds(600);
    let one_path = |origin, speedtest_active, secs| Episode {
        state: PathState::WanDown,
        onset_state: PathState::WanDown,
        cause: Verdict::InternetProblem,
        one_path: true,
        speedtest_active,
        ..mk_ep(at, secs, origin, None)
    };
    for (other, what) in
        [(one_path(IncidentOrigin::Observer, false, 120), "observer"), (one_path(IncidentOrigin::Network, true, 30), "load")]
    {
        let up = mk_session("up", t0, t0 + Duration::hours(2), "5 GHz", 100.0, vec![], fp.clone());
        let hit = mk_session(
            "hit",
            t0,
            t0 + Duration::hours(2),
            "5 GHz",
            99.0,
            vec![one_path(IncidentOrigin::Network, false, 120), other],
            fp.clone(),
        );
        let sessions = [up, hit];
        let c = compare(sessions.to_vec(), &CompareOpts::default());
        let fixed = one_path::reconcile(&sessions, &c).expect("the network episode is corrected");
        let report = &fixed[1].report;
        assert_eq!(report.episodes[0].cause, Verdict::WifiProblem, "{what}");
        assert_eq!(report.episodes[1].cause, Verdict::InternetProblem, "{what}: the cause stays");
    }
}

/// Task 0352 (0293 r1 f5): the compare row never prints "-75" for a signal that is not weak.
#[test]
fn the_compare_row_prints_a_signal_near_the_limit_as_the_rule_reads_it() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    for (signal, text) in [(-75.4, "-75 dBm"), (-75.0, "-75 dBm"), (-74.6, "-74.6 dBm")] {
        let fp = mk_fp(Some("02:00:00:00:00:04"), None, Some("198.51.100.0/24"));
        let mut a = mk_session("A", t0, t0 + Duration::hours(8), "5 GHz", 98.0, vec![], fp);
        a.report.ifaces[0].signal_med = Some(signal);
        let md = to_markdown(&compare(vec![a], &CompareOpts::default()));
        let row = md.lines().find(|l| l.starts_with("| A |")).unwrap();
        assert!(row.contains(&format!("| {text} |")), "{signal}: {row}");
    }
}

/// A session of the M15 rows: `at` = start seconds of its 10 s drops.
fn mk_point(label: &str, level: TrustLevel, avail: f64, at: &[i64]) -> SessionResult {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let fp = mk_fp(Some("02:00:00:00:00:04"), None, Some("198.51.100.0/24"));
    let eps = at.iter().map(|&s| mk_ep(t0 + Duration::seconds(s), 10, IncidentOrigin::Network, Some("5 GHz"))).collect();
    let mut s = mk_session(label, t0, t0 + Duration::hours(2), "5 GHz", avail, eps, fp);
    s.report.observer_trust.level = level;
    s
}

/// 2 drops that every point saw.
const SHARED: [i64; 2] = [600, 1200];

/// [`SHARED`] and 14 drops of one point.
fn shared_and_14_own() -> Vec<i64> {
    SHARED.into_iter().chain((0..14).map(|k| 2000 + 300 * k)).collect()
}

fn kinds(rep: &CompareReport) -> Vec<String> {
    rep.correlated.iter().map(|c| crate::analyze::snake(&c.kind)).collect()
}

fn count(rep: &CompareReport, kind: &str) -> usize {
    kinds(rep).iter().filter(|k| *k == kind).count()
}

fn codes(rep: &CompareReport) -> Vec<&str> {
    rep.findings_msg.iter().map(|m| m.code.as_str()).collect()
}

/// Per row, from the JSON the browser reads: marked "not ranked", outages, availability.
fn rows_read(rep: &CompareReport) -> Vec<(bool, u32, f64)> {
    let marked = |r: &SessionRow| serde_json::to_value(r).unwrap()["not_ranked"] == true;
    rep.sessions.iter().map(|r| (marked(r), r.outages, r.availability_pct)).collect()
}

/// Task 0222, M15 scenario 1: the 14 drops that only the polluted kitchen saw do not make it worse.
/// Its numbers stay as measured (review r1 f1: no real outage is hidden), and its row is marked.
/// Task 0412: the 2 drops that both saw are no shared outage either. The polluted kitchen confirms
/// nothing, so only the hall saw them, and one point alone is compared with nothing.
#[test]
fn m15_drops_that_only_a_polluted_observer_saw_are_not_confirmed_and_not_ranked() {
    let kitchen = mk_point("kitchen", TrustLevel::Polluted, 95.0, &shared_and_14_own());
    let hall = mk_point("hall", TrustLevel::Clean, 99.4, &SHARED);
    let rep = compare(vec![kitchen, hall], &CompareOpts::default());
    assert_eq!((count(&rep, "shared_outage"), count(&rep, "not_confirmed")), (0, 14), "{:?}", kinds(&rep));
    assert_eq!(codes(&rep), ["cf_same_net", "cf_window", "cf_polluted"], "{:?}", rep.findings);
    let note = &rep.findings_msg[2];
    assert_eq!((note.args["label"].as_str(), note.args["n"].as_str()), ("kitchen", "14"));
    assert_eq!(rows_read(&rep), [(true, 16, 95.0), (false, 2, 99.4)]);
    assert!((rep.sessions[0].outages_per_h - 8.0).abs() < 1e-9, "{}", rep.sessions[0].outages_per_h);
    let md = to_markdown(&rep);
    assert_eq!(md.matches("| not_confirmed |").count(), 14, "{md}");
    assert!(md.contains("not confirmed by a clean observer"), "{md}");
    assert!(md.contains("\n| kitchen (not ranked) |") && md.contains("\n| hall |"), "{md}");
}

/// M15 scenario 2: both polluted. A blind, no ranking and no network fault from the comparison.
#[test]
fn m15_two_polluted_observers_give_a_blind_and_no_claim() {
    let kitchen = mk_point("kitchen", TrustLevel::Polluted, 95.0, &shared_and_14_own());
    let hall = mk_point("hall", TrustLevel::Polluted, 99.4, &SHARED);
    let rep = compare(vec![kitchen, hall], &CompareOpts::default());
    assert_eq!(count(&rep, "not_confirmed"), 16, "{:?}", kinds(&rep));
    assert_eq!(codes(&rep), ["cf_same_net", "cf_window", "sb_no_clean_observer"], "{:?}", rep.findings);
    assert_eq!(rows_read(&rep), [(true, 16, 95.0), (true, 2, 99.4)]);
    let json = serde_json::to_value(&rep).unwrap();
    assert_eq!(
        (&json["blinds"][0]["element"], &json["blinds"][0]["by"], &json["blinds"][0]["msg"]["code"]),
        (&"network".into(), &"observer_polluted".into(), &"sb_no_clean_observer".into())
    );
}

/// M15 scenario 3: `caution` is tolerated. The output is the one of two clean observers.
#[test]
fn m15_caution_changes_nothing() {
    let run = |level| {
        let a = mk_point("kitchen", level, 95.0, &shared_and_14_own());
        let rep = compare(vec![a, mk_point("hall", TrustLevel::Clean, 99.4, &SHARED)], &CompareOpts::default());
        serde_json::to_value(&rep).unwrap()
    };
    let clean = run(TrustLevel::Clean);
    assert_eq!(run(TrustLevel::Caution), clean);
    assert!(clean.get("blinds").is_none() && clean["sessions"][0].get("not_ranked").is_none(), "no new key without a polluted observer");
}

/// M15 with three observers: a drop that only the polluted ones saw is not confirmed, also when
/// two of them share it. The two clean points are still ranked against each other.
#[test]
fn m15_polluted_observers_beside_clean_ones() {
    use TrustLevel::{Caution, Clean, Polluted};
    let kitchen = mk_point("kitchen", Polluted, 90.0, &[600, 3000]);
    let hall = mk_point("hall", Clean, 99.9, &[600]);
    let attic = mk_point("attic", Caution, 98.0, &[600, 4000]);
    let rep = compare(vec![kitchen, hall, attic], &CompareOpts::default());
    assert_eq!(kinds(&rep), ["shared_outage", "not_confirmed", "local_only"]);
    let line = rep.findings.iter().find(|f| f.contains("Best vs worst")).expect("hall and attic");
    assert!(line.contains("hall (") && line.contains("attic (") && !line.contains("kitchen"), "{line}");

    // A polluted pair shares a drop; the clean observer does not see it.
    let pair = [mk_point("p1", Polluted, 99.0, &[600]), mk_point("p2", Polluted, 99.0, &[600]), mk_point("ok", Clean, 100.0, &[])];
    let rep = compare(pair.to_vec(), &CompareOpts::default());
    assert_eq!(kinds(&rep), ["not_confirmed"]);
    assert_eq!(codes(&rep), ["cf_same_net", "cf_window", "cf_polluted", "cf_polluted"], "{:?}", rep.findings);
    assert_eq!(rows_read(&rep), [(true, 1, 99.0), (true, 1, 99.0), (false, 0, 100.0)]);

    // The same pair while the clean observer did not measure: no shared claim.
    let mut pair = pair.to_vec();
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    pair[2].gaps.push((t0 + Duration::seconds(500), t0 + Duration::seconds(700)));
    let rep = compare(pair, &CompareOpts::default());
    assert_eq!(kinds(&rep), ["not_confirmed"]);
    assert!(!codes(&rep).contains(&"cf_shared"), "{:?}", rep.findings);
}

/// Tasks 0399 and 0412 (M15): the only other point stayed up or failed too, but its observer is
/// polluted. There is nothing to compare: no incident and no finding that the point stayed online.
#[test]
fn m15_a_polluted_point_failed_or_up_is_no_witness() {
    use TrustLevel::{Clean, Polluted};
    let sessions = vec![mk_point("hit", Clean, 99.0, &[600]), mk_point("dirty", Polluted, 100.0, &[])];
    let rep = compare(sessions, &CompareOpts::default());
    assert!(rep.correlated.is_empty(), "{:?}", kinds(&rep));
    assert!(!codes(&rep).contains(&"cf_local") && !to_markdown(&rep).contains("stayed online"), "{:?}", rep.findings);

    // Beside a clean point that stayed up, the clean witness counts alone.
    let three = vec![mk_point("dirty", Polluted, 100.0, &[]), mk_point("ok", Clean, 100.0, &[]), mk_point("hit", Clean, 99.0, &[600])];
    let rep = compare(three, &CompareOpts::default());
    assert_eq!(kinds(&rep), ["local_only"]);
    assert_eq!(rep.correlated[0].unaffected, ["ok"]);
    assert!(rep.correlated[0].detail.contains("1 other observer(s)"), "{}", rep.correlated[0].detail);

    // A polluted point that failed too takes no part (0412; was a shared outage, 0222), and a
    // polluted point that stayed up beside them is no witness: the clean point is alone.
    let both = vec![mk_point("a", Clean, 99.0, &[600]), mk_point("b", Polluted, 99.0, &[600]), mk_point("c", Polluted, 100.0, &[])];
    let rep = compare(both, &CompareOpts::default());
    assert!(rep.correlated.is_empty(), "{:?}", kinds(&rep));
    assert!(!codes(&rep).contains(&"cf_shared"), "{:?}", rep.findings);
}

/// Task 0412 r1 f2: a short clean drop inside a long outage of a polluted point hides only the
/// part of that outage at the time of the drop. The rest is `not_confirmed` and counted as such,
/// also when the clean drop makes no incident (no second clean point).
#[test]
fn m15_a_clean_blip_hides_only_its_part_of_a_long_polluted_outage() {
    use TrustLevel::{Clean, Polluted};
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut long = mk_point("b", Polluted, 50.0, &[600]);
    long.report.episodes[0].end = t0 + Duration::seconds(4200);
    let blip = mk_point("a", Clean, 99.9, &[2400]);
    let spans = |rep: &CompareReport| -> Vec<(String, i64, i64)> {
        let at = |t: DateTime<Utc>| (t - t0).num_seconds();
        rep.correlated.iter().map(|c| (crate::analyze::snake(&c.kind), at(c.start), at(c.end))).collect()
    };
    let rows = [
        ("clean C up", vec![long.clone(), blip.clone(), mk_point("c", Clean, 100.0, &[])], "local_only"),
        ("no second clean point", vec![long, blip], ""),
    ];
    for (name, sessions, middle) in rows {
        let rep = compare(sessions, &CompareOpts::default());
        let mut want = vec![("not_confirmed".to_string(), 600, 2398)];
        if !middle.is_empty() {
            want.push((middle.to_string(), 2400, 2410));
        }
        want.push(("not_confirmed".to_string(), 2412, 4200));
        assert_eq!(spans(&rep), want, "{name}");
        let note = rep.findings_msg.iter().find(|m| m.code == "cf_polluted").expect(name);
        assert_eq!(note.args["n"].as_str(), "2", "{name}");
    }
}

/// Task 0399 (M15): the cable of a polluted point that stayed up proves nothing: no "Wi-Fi only"
/// outage. Task 0412: its Wi-Fi that failed takes no part either, so the clean point is alone and
/// no incident names an AP or a line fault.
#[test]
fn m15_the_cable_of_a_polluted_observer_names_no_wifi_only_outage() {
    use TrustLevel::{Clean, Polluted};
    for (level, want) in [(Clean, &["wifi_only_outage"][..]), (Polluted, &[][..])] {
        let plain = mk_point("a", Clean, 99.0, &[600]);
        let mut dual = mk_point("b", level, 99.0, &[600]);
        dual.report.episodes[0].cause = Verdict::WifiProblem;
        let rep = compare(vec![plain, dual], &CompareOpts::default());
        assert_eq!(kinds(&rep), want, "{level:?}");
    }
}
