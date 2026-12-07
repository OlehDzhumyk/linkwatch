//! Tests of `compare`.
use super::*;
use crate::analyze::{BandStats, Episode, IfaceReport, Report};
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
/// stayed up (ADR 0010). (state, cause, one path, same network, origin, cause after)
#[test]
fn a_concurrent_session_that_stayed_up_disproves_a_layer_of_one_path() {
    use PathState::{DnsDown, IspDown, WanDown};
    use Verdict::{Dns, InternetProblem, LineProblem, UpstreamProblem, WifiProblem};
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    use IncidentOrigin::Network;
    let rows = [
        (IspDown, LineProblem, true, true, Network, WifiProblem),
        (WanDown, InternetProblem, true, true, Network, WifiProblem),
        (WanDown, UpstreamProblem, true, true, Network, WifiProblem),
        // `dns_down` proves that the radio carried traffic: no Wi-Fi fault.
        (DnsDown, Dns, true, true, Network, Dns),
        // A layer that two paths of the session proved together stays.
        (IspDown, LineProblem, false, true, Network, LineProblem),
        // `Unknown` network match: the other session proves nothing.
        (IspDown, LineProblem, true, false, Network, LineProblem),
    ];
    for (state, cause, one_path, same, origin, want) in rows {
        let fp = if same { mk_fp(Some("00:00:5e:00:53:04"), None, Some("192.0.2.0/24")) } else { NetworkFingerprint::default() };
        let ep = Episode { state, onset_state: state, cause, one_path, ..mk_ep(t0 + Duration::seconds(600), 120, origin, None) };
        let up = mk_session("up", t0, t0 + Duration::hours(2), "5 GHz", 100.0, vec![], fp.clone());
        let hit = mk_session("hit", t0, t0 + Duration::hours(2), "5 GHz", 99.0, vec![ep], fp);
        let sessions = [up, hit];
        let c = compare(sessions.to_vec(), &CompareOpts::default());
        assert_eq!(c.network_matches[0].match_kind == NetworkMatch::Same, same, "{cause:?}");
        let fixed = one_path::reconcile(&sessions, &c);
        let report = &fixed.as_deref().unwrap_or(&sessions)[1].report;
        assert_eq!(report.episodes[0].cause, want, "{state:?} {cause:?} one path {one_path} same network {same}");
        assert_eq!(fixed.is_some(), want != cause, "{cause:?}: changed only when the cause changes");
        if want != cause {
            assert_eq!(report.incidents.get(want.as_str()), Some(&1), "the incident moves with its cause");
        }
    }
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
        assert_eq!(report.incidents.get(Verdict::WifiProblem.as_str()), Some(&1), "{what}: one Wi-Fi incident");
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
