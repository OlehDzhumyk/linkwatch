//! Task 0261 (from 0319, ADR 0010): the outage row of a layer that one path named alone
//! (`Episode::is_one_path_layer`) says in the Markdown report that the router itself is not
//! excluded. The same layer of two paths, or a one-path episode without a layer, does not.

use super::*;
use crate::verdict::ROUTER_NOT_EXCLUDED;

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

/// A network-caused 30 s outage of `iface` that one path (`one_path`) or more named `cause`.
fn outage(iface: &str, role: IfaceRole, state: PathState, cause: Verdict, one_path: bool) -> Episode {
    Episode {
        iface: iface.into(),
        role,
        start: t0(),
        end: t0() + Duration::seconds(30),
        duration_s: 30.0,
        ticks: 30,
        state,
        onset_state: state,
        cause,
        origin: IncidentOrigin::Network,
        band: None,
        speedtest_active: false,
        context: vec!["context line".into()],
        context_msg: vec![],
        finding: attribution::Finding::network(),
        one_path,
        part_proven: false,
    }
}

/// The outage table row of `iface` in the Markdown report of `ep`.
fn row(ep: Episode) -> String {
    let iface = ep.iface.clone();
    let r = Report { episodes: vec![ep], micro_max_s: 2.0, ..Default::default() };
    let md = to_markdown(&r);
    md.lines().find(|l| l.starts_with('|') && l.contains(&format!("| {iface} |"))).unwrap_or_else(|| panic!("no row: {md}")).to_string()
}

#[test]
fn the_markdown_row_of_a_one_path_layer_says_that_the_router_is_not_excluded() {
    use IfaceRole::{Ethernet, Wifi};
    use PathState::{DnsDown, IspDown, LanDown, WanDown};
    // (name, iface, role, state, cause, one path, caveat in the row)
    let rows = [
        ("Wi-Fi only, line", "wlo1", Wifi, IspDown, Verdict::LineProblem, true, true),
        ("Ethernet only, internet", "eth0", Ethernet, WanDown, Verdict::InternetProblem, true, true),
        ("Ethernet only, DNS", "eth0", Ethernet, DnsDown, Verdict::Dns, true, true),
        ("two paths, line", "eth0", Ethernet, IspDown, Verdict::LineProblem, false, false),
        ("one path, no layer", "wlo1", Wifi, LanDown, Verdict::SinglePath, true, false),
    ];
    for (name, iface, role, state, cause, one_path, caveat) in rows {
        let line = row(outage(iface, role, state, cause, one_path));
        assert_eq!(line.contains(ROUTER_NOT_EXCLUDED), caveat, "{name}: {line}");
        assert!(line.contains(&format!("| {} |", snake(&cause))), "{name}: the cause stays: {line}");
        assert!(line.contains("context line"), "{name}: the context stays: {line}");
    }
}
