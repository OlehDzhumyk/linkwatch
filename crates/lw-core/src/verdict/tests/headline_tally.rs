//! The dominant cause of the headline (step 2 of the Rule). Task 0496 f4: it counts network
//! incidents, not episodes, as the count line does. A failure of two paths at once is one
//! incident and one vote.

use super::*;

/// `e` as an episode of `iface` with `cause`, from `at` s for `secs` s.
fn at(iface: &str, cause: Verdict, at: i64, secs: i64, e: Episode) -> Episode {
    let role = if iface == "eth0" { IfaceRole::Ethernet } else { IfaceRole::Wifi };
    let start = t0() + Duration::seconds(at);
    Episode { iface: iface.into(), role, start, end: start + Duration::seconds(secs), duration_s: secs as f64, cause, ..e }
}

/// A network episode of `iface` with `cause`, from `at` s for `secs` s.
fn net(iface: &str, cause: Verdict, at_s: i64, secs: i64) -> Episode {
    at(iface, cause, at_s, secs, net_ep(cause, secs))
}

/// One router incident at `at` s: both paths fail for `secs` s.
fn router(at_s: i64, secs: i64) -> [Episode; 2] {
    [net("wlo1", Verdict::RouterProblem, at_s, secs), net("eth0", Verdict::RouterProblem, at_s, secs)]
}

/// `eps`, each one its own incident: the episode `i` starts `i` days after [`t0`], so no two of
/// them overlap.
fn apart(eps: Vec<Episode>) -> Vec<Episode> {
    eps.into_iter().enumerate().map(|(i, e)| at(&e.iface.clone(), e.cause, i as i64 * 86_400, e.duration_s as i64, e)).collect()
}

/// The dominant cause of `eps`, each one its own incident ([`apart`]).
fn dominant(eps: Vec<Episode>) -> Option<Verdict> {
    dominant_cause(&report(vec![], apart(eps), 0, 0))
}

fn two_paths(mut episodes: Vec<Episode>) -> Report {
    episodes.sort_by_key(|e| e.start);
    report(vec![iface(IfaceRole::Wifi, None), iface(IfaceRole::Ethernet, None)], episodes, 0, 0)
}

#[test]
fn the_headline_layer_counts_incidents_not_episodes() {
    let wifi = |at_s: i64, secs: i64| net("wlo1", Verdict::WifiProblem, at_s, secs);
    // (case, episodes, headline code)
    let rows: [(&str, Vec<Episode>, &str); 3] = [
        (
            "3 Wi-Fi incidents of 60 s, 2 router incidents of 2 episodes of 20 s",
            [vec![wifi(100, 60), wifi(1000, 60), wifi(2000, 60)], router(3000, 20).to_vec(), router(4000, 20).to_vec()].concat(),
            "wifi",
        ),
        (
            "equal incidents: the more outage seconds win",
            [vec![wifi(100, 60), wifi(1000, 60)], router(3000, 20).to_vec(), router(4000, 20).to_vec()].concat(),
            "wifi",
        ),
        (
            "equal incidents and seconds: the later layer in tie order wins",
            [vec![wifi(100, 20)], router(3000, 20).to_vec()].concat(),
            "router",
        ),
    ];
    for (case, episodes, code) in rows {
        let h = headline(&two_paths(episodes.clone()), None);
        assert_eq!(h.code, code, "{case}: {h:?}");
        // The support pack joins the sessions one after the other: the episodes are not by start.
        let mut joined = two_paths(episodes);
        joined.episodes.reverse();
        assert_eq!(headline(&joined, None).code, code, "{case}, episodes not by start");
    }
}

#[test]
fn dominant_cause_skips_observer_load_provoked_and_neutral_causes() {
    let eps = vec![
        ep(Verdict::RouterProblem, 600, IncidentOrigin::Observer, false),
        ep(Verdict::Dns, 30, IncidentOrigin::Network, true), // load-provoked: speed test, <= 45 s
        ep(Verdict::AllOk, 300, IncidentOrigin::Network, false),
        ep(Verdict::Unknown, 300, IncidentOrigin::Network, false),
        net_ep(Verdict::LineProblem, 10),
    ];
    assert_eq!(dominant(eps), Some(Verdict::LineProblem));
    assert_eq!(dominant_cause(&Report::default()), None);
}

#[test]
fn a_long_episode_during_a_speed_test_still_counts() {
    let eps = vec![ep(Verdict::Dns, 46, IncidentOrigin::Network, true)];
    assert_eq!(dominant(eps), Some(Verdict::Dns));
}

#[test]
fn dominant_cause_prefers_count_then_duration() {
    // Two short line episodes beat one long router episode.
    let eps = vec![net_ep(Verdict::LineProblem, 5), net_ep(Verdict::LineProblem, 5), net_ep(Verdict::RouterProblem, 900)];
    assert_eq!(dominant(eps), Some(Verdict::LineProblem));
    // Same count: the longer total wins.
    let eps = vec![net_ep(Verdict::LineProblem, 5), net_ep(Verdict::RouterProblem, 900)];
    assert_eq!(dominant(eps), Some(Verdict::RouterProblem));
    // Same count and same total: the later verdict in key order wins.
    let eps = vec![net_ep(Verdict::RouterProblem, 10), net_ep(Verdict::Dns, 10)];
    assert_eq!(dominant(eps), Some(Verdict::Dns));
}

#[test]
fn mixed_loses_a_tie_to_a_concrete_layer() {
    // Same count and same total: the concrete layer wins; Mixed has the lowest key.
    let eps = vec![net_ep(Verdict::Mixed, 10), net_ep(Verdict::LineProblem, 10)];
    assert_eq!(dominant(eps), Some(Verdict::LineProblem));
    // More Mixed episodes beat one concrete episode.
    let eps = vec![net_ep(Verdict::Mixed, 10), net_ep(Verdict::Mixed, 10), net_ep(Verdict::LineProblem, 10)];
    assert_eq!(dominant(eps), Some(Verdict::Mixed));
    // `UpstreamProblem` names no single layer beyond the router: it loses a tie to the line and
    // wins one against `Mixed`.
    let eps = vec![net_ep(Verdict::UpstreamProblem, 10), net_ep(Verdict::LineProblem, 10)];
    assert_eq!(dominant(eps), Some(Verdict::LineProblem));
    let eps = vec![net_ep(Verdict::Mixed, 10), net_ep(Verdict::UpstreamProblem, 10)];
    assert_eq!(dominant(eps), Some(Verdict::UpstreamProblem));
    // Task 0299: `SinglePath` names no layer, so it is the vaguest and loses every tie.
    for layer in [Verdict::Mixed, Verdict::UpstreamProblem, Verdict::LineProblem, Verdict::InternetProblem, Verdict::Dns] {
        let eps = vec![net_ep(Verdict::SinglePath, 10), net_ep(layer, 10)];
        assert_eq!(dominant(eps), Some(layer), "{layer:?}");
    }
}

/// ADR 0009 addendum: `UpstreamProblem` keeps its vote against layers inside the router, and the
/// headline names a located layer beyond the router only when located episodes are at least
/// `LOCATED_SHARE_MIN` of all episodes beyond the router.
#[test]
fn an_upstream_winner_yields_to_a_located_layer_only_with_a_fair_share() {
    let n = |v: Verdict, k: usize| (0..k).map(move |_| net_ep(v, 10));
    let cause = |groups: Vec<(Verdict, usize)>| {
        let eps: Vec<Episode> = groups.into_iter().flat_map(|(v, k)| n(v, k)).collect();
        dominant(eps)
    };
    use Verdict::{InternetProblem as Internet, LineProblem as Line, RouterProblem as Router, UpstreamProblem as Up};
    // One located episode in four or more beyond the router: too small a share.
    assert_eq!(cause(vec![(Up, 3), (Internet, 1), (Router, 2)]), Some(Up));
    assert_eq!(cause(vec![(Up, 10), (Line, 1), (Router, 4)]), Some(Up));
    assert_eq!(cause(vec![(Up, 20), (Internet, 1)]), Some(Up));
    assert_eq!(cause(vec![(Up, 3), (Line, 1)]), Some(Up));
    // Two in five: the headline names the located layer.
    assert_eq!(cause(vec![(Up, 3), (Line, 2)]), Some(Line));
    // Exactly the share (1 in 3) passes; the located layer with the most votes wins.
    assert_eq!(cause(vec![(Up, 2), (Internet, 1)]), Some(Internet));
    assert_eq!(cause(vec![(Up, 4), (Line, 1), (Internet, 2)]), Some(Internet));
    // The rule applies only when `UpstreamProblem` wins: a router winner stays.
    assert_eq!(cause(vec![(Up, 2), (Line, 2), (Router, 3)]), Some(Router));
    // A located episode that the observer explains does not count.
    let eps = vec![net_ep(Up, 60), attributed(Line, 10, Attribution::ObserverConfirmed)];
    assert_eq!(dominant(eps), Some(Up));
    // The headline uses the same rule.
    let ifaces = vec![iface(IfaceRole::Wifi, None), iface(IfaceRole::Ethernet, None)];
    let eps = vec![net_ep(Up, 60), net_ep(Up, 60), net_ep(Line, 10)];
    assert_eq!(headline(&report(ifaces, apart(eps), 3, 0), None).verdict, Some(Line));
}

#[test]
fn dominant_cause_counts_only_network_caused_attributions() {
    // The long line episode would win by duration. The short DNS episode is a plain network
    // incident. The line episode counts only when its attribution keeps it as a network incident.
    let cases = [
        (Attribution::Network, Verdict::LineProblem),
        (Attribution::NetworkDespiteHost, Verdict::LineProblem),
        (Attribution::HostAndNetwork, Verdict::LineProblem),
        (Attribution::ObserverLikely, Verdict::Dns),
        (Attribution::ObserverConfirmed, Verdict::Dns),
        (Attribution::Inconclusive, Verdict::Dns),
    ];
    for (attribution, want) in cases {
        let eps = vec![attributed(Verdict::LineProblem, 600, attribution), net_ep(Verdict::Dns, 10)];
        assert_eq!(dominant(eps), Some(want), "attribution {attribution:?}");
    }
}
