//! Task 0496 f4: the headline layer counts network incidents, not episodes, as the count line
//! does. A failure of two paths at once is one incident and one vote.

use super::*;

/// A network episode of `iface` with `cause`, from `at` s for `secs` s.
fn at(iface: &str, cause: Verdict, at: i64, secs: i64) -> Episode {
    let role = if iface == "eth0" { IfaceRole::Ethernet } else { IfaceRole::Wifi };
    let start = t0() + Duration::seconds(at);
    Episode { iface: iface.into(), role, start, end: start + Duration::seconds(secs), ..net_ep(cause, secs) }
}

/// One router incident at `at` s: both paths fail for `secs` s.
fn router(at_s: i64, secs: i64) -> [Episode; 2] {
    [at("wlo1", Verdict::RouterProblem, at_s, secs), at("eth0", Verdict::RouterProblem, at_s, secs)]
}

fn two_paths(mut episodes: Vec<Episode>) -> Report {
    episodes.sort_by_key(|e| e.start);
    report(vec![iface(IfaceRole::Wifi, None), iface(IfaceRole::Ethernet, None)], episodes, 0, 0)
}

#[test]
fn the_headline_layer_counts_incidents_not_episodes() {
    let wifi = |at_s: i64, secs: i64| at("wlo1", Verdict::WifiProblem, at_s, secs);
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
        let h = headline(&two_paths(episodes), None);
        assert_eq!(h.code, code, "{case}: {h:?}");
    }
}
