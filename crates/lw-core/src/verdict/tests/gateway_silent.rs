//! Task 0525: a report without an outage does not call a path clean whose router did not answer.

use super::*;
use crate::analyze::{GatewayReplies, RouterReport};

fn path(role: IfaceRole, answered: u64) -> IfaceReport {
    let gateway = GatewayReplies { answered, dropped: 600 - answered, lost: 0 };
    IfaceReport { ticks: 600, had_link: true, gateway, ..iface(role, None) }
}

fn text(list: &str) -> String {
    format!("No network outage was recorded, but the router layer is not measured on {list}: the router did not answer enough probes.")
}

#[test]
fn a_healthy_sentence_gives_way_to_the_silent_router() {
    use IfaceRole::{Ethernet, Wifi};
    let with = |observer, load, ifaces| Report { load_incidents: load, ..report(ifaces, vec![], 0, observer) };
    // (case, report, live verdict, the paths that the sentence names)
    let rows = [
        ("one path", with(0, 0, vec![path(Ethernet, 0)]), None, "Ethernet"),
        ("one path, live", with(0, 0, vec![path(Ethernet, 0)]), live_one(Verdict::AllOk), "Ethernet"),
        ("one path, speed-test drop", with(0, 1, vec![path(Ethernet, 0)]), None, "Ethernet"),
        ("two paths, one silent", with(0, 0, vec![path(Ethernet, 600), path(Wifi, 0)]), None, "Wifi"),
        ("two paths, both silent", with(0, 0, vec![path(Ethernet, 0), path(Wifi, 0)]), live(Verdict::AllOk), "Ethernet, Wifi"),
        ("observer incidents", with(2, 0, vec![path(Ethernet, 600), path(Wifi, 0)]), None, "Wifi"),
        ("one path in two sessions of a pack", with(0, 0, vec![path(Wifi, 0), path(Wifi, 0)]), None, "Wifi"),
    ];
    for (case, r, live, list) in rows {
        let h = headline(&r, live);
        assert_eq!(h.code, "gateway_silent", "{case}");
        check(&h, "gateway_silent", &[("iface", list)], &text(list));
    }
}

#[test]
fn a_silent_router_replaces_no_sentence_that_says_more() {
    let silent = || vec![path(IfaceRole::Ethernet, 0)];
    let resets = Some(RouterReport { samples: 100, uptime_resets: 3, ..Default::default() });
    // (case, report, headline code)
    let rows = [
        ("the router answered", report(vec![path(IfaceRole::Ethernet, 600)], vec![], 0, 0), "single_clean"),
        ("a layer", report(silent(), vec![net_ep(Verdict::UpstreamProblem, 30)], 1, 0), "upstream"),
        ("inconclusive incidents", Report { inconclusive_incidents: 1, ..report(silent(), vec![], 0, 0) }, "inconclusive"),
        ("long loss", Report { findings_msg: vec![degraded_msg("eth0", "31")], ..report(silent(), vec![], 0, 0) }, "degraded"),
        ("router resets", Report { router: resets, ..report(silent(), vec![], 0, 0) }, "router_resets"),
    ];
    for (case, r, code) in rows {
        assert_eq!(headline(&r, None).code, code, "{case}");
    }
}
