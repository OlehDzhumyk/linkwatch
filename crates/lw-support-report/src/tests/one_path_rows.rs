//! Task 0261 (from 0319, ADR 0010): the incident row of a layer that one path named alone says,
//! in the pack language, that the router itself is not excluded, as the Markdown report does. The
//! row keeps the cause of the report (`linkwatch analyze`); a cause that a concurrent session on
//! the same network corrected (`compare::one_path::reconcile`) is no one-path layer any more.

use super::*;
use lw_core::verdict::ROUTER_NOT_EXCLUDED;
use lw_core::verdict::text::router_not_excluded_uk;

/// A one-path (`one_path`) or two-path network outage of `iface`, 30 s, one hour after the start.
fn outage(iface: &str, role: IfaceRole, state: PathState, cause: Verdict, one_path: bool) -> Episode {
    let start = DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::hours(1);
    Episode { one_path, ..mk_ep(iface, role, start, 30, state, cause, IncidentOrigin::Network, false) }
}

/// The pack of one session with the paths `ifaces` and the outage `ep`, in `lang`.
fn pack(ifaces: &[(&str, IfaceRole)], ep: Episode, lang: SupportLang) -> SupportPack {
    let ifaces = ifaces.iter().map(|&(name, role)| mk_iface(name, role, 99.9, 1, None, None)).collect();
    let s = mk_session("s1", "kitchen", None, 8.0, ifaces, vec![ep]);
    let input = SupportInput { sessions: std::slice::from_ref(&s), site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { lang, ..Default::default() })
}

#[test]
fn the_pack_row_of_a_one_path_layer_says_that_the_router_is_not_excluded() {
    use IfaceRole::{Ethernet, Wifi};
    use PathState::{DnsDown, IspDown, LanDown, WanDown};
    use SupportLang::{En, Uk};
    let wifi: &[(&str, IfaceRole)] = &[("wlo1", Wifi)];
    let eth: &[(&str, IfaceRole)] = &[("eth0", Ethernet)];
    let both: &[(&str, IfaceRole)] = &[("eth0", Ethernet), ("wlo1", Wifi)];
    // (name, paths, outage, language, the caveat that the row shows)
    let rows = [
        ("Wi-Fi only, line, EN", wifi, outage("wlo1", Wifi, IspDown, Verdict::LineProblem, true), En, Some(ROUTER_NOT_EXCLUDED)),
        ("Wi-Fi only, line, UK", wifi, outage("wlo1", Wifi, IspDown, Verdict::LineProblem, true), Uk, Some(router_not_excluded_uk())),
        ("Ethernet only, internet", eth, outage("eth0", Ethernet, WanDown, Verdict::InternetProblem, true), En, Some(ROUTER_NOT_EXCLUDED)),
        ("Ethernet only, DNS, UK", eth, outage("eth0", Ethernet, DnsDown, Verdict::Dns, true), Uk, Some(router_not_excluded_uk())),
        ("two paths, line", both, outage("eth0", Ethernet, IspDown, Verdict::LineProblem, false), En, None),
        ("one path, no layer", wifi, outage("wlo1", Wifi, LanDown, Verdict::SinglePath, true), En, None),
    ];
    for (name, paths, ep, lang, caveat) in rows {
        let cause = ep.cause.as_str();
        let p = pack(paths, ep, lang);
        let row = p.incidents.first().unwrap_or_else(|| panic!("{name}: no row"));
        assert_eq!(row.cause, cause, "{name}: the cause of the report");
        let shown: Vec<&str> = [ROUTER_NOT_EXCLUDED, router_not_excluded_uk()].into_iter().filter(|c| row.detail.contains(c)).collect();
        assert_eq!(shown, caveat.into_iter().collect::<Vec<_>>(), "{name}: {}", row.detail);
        if let Some(c) = caveat {
            assert!(render_markdown(&p).contains(c), "{name}: the Markdown pack shows the row");
        }
    }
}

/// A concurrent cable session on the same network stayed up: the pack corrects the cause of the
/// one Wi-Fi path to a Wi-Fi fault (`reconcile`), and the corrected row has no caveat. The
/// single-session report keeps the layer; this difference is in the task file (R4 follow-up).
#[test]
fn a_corrected_one_path_row_has_the_corrected_cause_and_no_caveat() {
    let ep = outage("wlo1", IfaceRole::Wifi, PathState::IspDown, Verdict::LineProblem, true);
    let cable = mk_session("c1", "P1", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None)], vec![]);
    let wifi = mk_session("w1", "P2", None, 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(-60.0), None)], vec![ep]);
    let input = SupportInput { sessions: &[cable, wifi], site: None, router_audit: None, cve: None, router_log: &[] };
    let p = build_pack(&input, &SupportOpts::default());
    let row = p.incidents.first().expect("the Wi-Fi row");
    assert_eq!(row.cause, Verdict::WifiProblem.as_str(), "{row:?}");
    assert!(!row.detail.contains(ROUTER_NOT_EXCLUDED), "{row:?}");
}

/// Task 0478 (0261 r1 f2): the caveat is shown beside the evidence, never in place of it. The row
/// shows the caveat and at most 3 evidence details (context messages, then DOCSIS notes).
#[test]
fn the_caveat_does_not_take_a_slot_of_the_evidence() {
    let note = |i: usize| lw_model::Msg { code: format!("c_t{i}"), args: Default::default(), text: format!("note {i}") };
    // (context messages, one-path layer, the details that the row shows)
    let rows: [(usize, bool, &[&str]); 6] = [
        (0, true, &[ROUTER_NOT_EXCLUDED]),
        (2, true, &[ROUTER_NOT_EXCLUDED, "note 1", "note 2"]),
        (3, true, &[ROUTER_NOT_EXCLUDED, "note 1", "note 2", "note 3"]),
        (4, true, &[ROUTER_NOT_EXCLUDED, "note 1", "note 2", "note 3"]),
        (3, false, &["note 1", "note 2", "note 3"]),
        (4, false, &["note 1", "note 2", "note 3"]),
    ];
    for (n, one_path, want) in rows {
        let mut ep = outage("wlo1", IfaceRole::Wifi, PathState::IspDown, Verdict::LineProblem, one_path);
        ep.context_msg = (1..=n).map(note).collect();
        let p = pack(&[("wlo1", IfaceRole::Wifi)], ep, SupportLang::En);
        let row = p.incidents.first().expect("the row");
        assert_eq!(row.detail, want.join("; "), "{n} messages, one path {one_path}");
    }
}
