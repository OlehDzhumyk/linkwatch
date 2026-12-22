//! A channel much busier than usual in the pack (task 0636): the finding of its session stays, also in
//! a comparison, and the outages in that time blame neither the router nor the line.

use super::*;
use crate::analyze::attribution::{Attribution, NetworkCause};

fn busy(point: &str, id: &str) -> SessionResult {
    let start = DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::hours(1);
    let mut ep = mk_ep("wlo1", IfaceRole::Wifi, start, 30, PathState::LanDown, Verdict::SinglePath, IncidentOrigin::Network, false);
    ep.finding.attribution = Attribution::Inconclusive;
    ep.finding.network_causes = vec![NetworkCause::BusyChannel];
    let mut s = mk_session(id, point, None, 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 1, Some(-55.0), None)], vec![ep]);
    s.report.findings_msg = vec![
        lw_model::msg!(
            "f_busy_raised",
            "{iface}: busier from {from} to {to}: {busy}%, {usual}% is usual; {fail}%, {fail_other}%, {stalls}.",
            iface = "wlo1",
            from = "01-15 09:00",
            to = "01-15 09:30",
            busy = "22",
            usual = "0.1",
            fail = "6.7",
            fail_other = "0.04",
            stalls = "4"
        ),
        lw_model::msg!(
            "f_busy_raised_signal",
            "{iface}: {from} to {to}: {dbm} dBm, {usual} dBm is usual.",
            iface = "wlo1",
            from = "01-15 09:00",
            to = "01-15 09:30",
            dbm = "-71",
            usual = "-64"
        ),
    ];
    s
}

#[test]
fn the_pack_of_one_or_two_sessions_names_the_busy_time_and_blames_nobody() {
    let sessions = [busy("kitchen", "b1"), mk_session("b2", "bedroom", None, 8.0, vec![], vec![])];
    let rows = [
        (SupportLang::En, "22%, 0.1% is usual", "-71 dBm, -64 dBm is usual"),
        (SupportLang::Uk, "22% часу, а зазвичай 0.1%", "-71 дБм, а зазвичай -64 дБм"),
    ];
    for (lang, channel, signal) in rows {
        for n in [1, 2] {
            let input = SupportInput { sessions: &sessions[..n], site: None, router_audit: None, cve: None, router_log: &[] };
            let pack = build_pack(&input, &SupportOpts { audience: Audience::Isp, lang, ..Default::default() });
            let md = render_markdown(&pack);
            assert!(md.contains(channel) && md.contains(signal), "{lang:?}, {n} session(s): {md}");
            assert!(pack.incidents.iter().all(|i| i.inconclusive), "{lang:?}, {n} session(s)");
            assert!(!pack.asks.iter().any(|a| a.code == "isp_check_access_line"), "{:?}", pack.asks);
        }
    }
}
