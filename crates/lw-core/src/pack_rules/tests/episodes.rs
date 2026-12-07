//! Pack rules that read episodes: the times the asks may quote and the rows the table keeps
//! (task 0369).

use super::*;
use crate::analyze::Episode;
use crate::analyze::attribution::{Attribution, Finding};
use crate::model::{IfaceRole, IncidentOrigin, PathState, Verdict};
use chrono::{DateTime, Duration, Utc};

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

/// A network-caused episode of `cause` that starts `min` minutes after `t0` and lasts `secs`.
fn ep(cause: Verdict, min: i64, secs: i64) -> Episode {
    Episode {
        iface: "eth0".into(),
        role: IfaceRole::Ethernet,
        start: t0() + Duration::minutes(min),
        end: t0() + Duration::minutes(min) + Duration::seconds(secs),
        duration_s: secs as f64,
        ticks: secs as u32,
        state: PathState::IspDown,
        onset_state: PathState::IspDown,
        cause,
        origin: IncidentOrigin::Network,
        band: None,
        speedtest_active: false,
        context: vec![],
        context_msg: vec![],
        finding: Finding::network(),
        one_path: false,
    }
}

fn inconclusive(mut e: Episode) -> Episode {
    e.finding.attribution = Attribution::Inconclusive;
    e
}

fn one_path(mut e: Episode) -> Episode {
    e.one_path = true;
    e
}

/// The times of `eps`, each named by its index.
fn times(eps: &[Episode]) -> AskTimes<usize> {
    AskTimes::from_episodes(eps.iter().enumerate().map(|(i, e)| (e, i)))
}

#[test]
fn each_ask_may_quote_only_the_confirmed_times_of_its_layer() {
    use Verdict::*;
    let eps = [
        ep(UpstreamProblem, 6, 10),
        ep(RouterProblem, 5, 10),
        ep(Dns, 4, 10),
        ep(InternetProblem, 3, 10),
        inconclusive(ep(LineProblem, 2, 10)),
        ep(WifiProblem, 1, 10),
        ep(Dns, 0, 10),
    ];
    let t = times(&eps);
    assert_eq!((t.router(), t.dns()), (&[1][..], &[2, 6][..]));
    assert!(!t.names_line(), "an inconclusive line episode is no line time");
    assert_eq!(t.isp(), &[0], "without a line time the ISP ask quotes the upstream times");

    let with_line = times(&[ep(UpstreamProblem, 2, 10), ep(LineProblem, 1, 10)]);
    assert!(with_line.names_line());
    assert_eq!(with_line.isp(), &[1], "with a line time the ISP ask quotes only line times");
}

#[test]
fn every_path_is_claimed_only_when_no_outage_came_from_one_path_alone() {
    use Verdict::*;
    let rows: [(&str, Vec<Episode>, OutagePaths); 5] = [
        ("no outage beyond the router", vec![ep(RouterProblem, 0, 10)], OutagePaths::Every),
        ("all on every path", vec![ep(LineProblem, 1, 10), ep(UpstreamProblem, 0, 10)], OutagePaths::Every),
        ("all on one path", vec![one_path(ep(LineProblem, 1, 10)), one_path(ep(InternetProblem, 0, 10))], OutagePaths::One),
        ("some on one path", vec![one_path(ep(LineProblem, 1, 10)), ep(UpstreamProblem, 0, 10)], OutagePaths::Partly),
        ("an inconclusive one-path outage does not count", vec![inconclusive(one_path(ep(LineProblem, 0, 10)))], OutagePaths::Every),
    ];
    for (name, eps, want) in rows {
        assert_eq!(times(&eps).paths, want, "{name}");
    }
}

#[test]
fn the_provider_reads_network_caused_rows_first_and_others_the_longest() {
    // Newest first: (inconclusive, seconds).
    let rows = [(true, 300.0), (false, 5.0), (false, 9.0), (true, 200.0), (false, 9.0)];
    let key = |r: &(bool, f64)| *r;
    let kept = |order: RowOrder| order.keep(&rows, 3, key).into_iter().map(|r| r.1).collect::<Vec<_>>();
    assert_eq!(RowOrder::of(Audience::Isp), RowOrder::NetworkFirst);
    assert_eq!(RowOrder::of(Audience::Landlord), RowOrder::Longest);
    assert_eq!(RowOrder::of(Audience::Admin), RowOrder::Longest);
    assert_eq!(kept(RowOrder::NetworkFirst), [5.0, 9.0, 9.0], "network-caused first, still newest first");
    assert_eq!(kept(RowOrder::Longest), [300.0, 9.0, 200.0], "the longest; equal duration: the newer");
}

#[test]
fn only_the_admin_without_a_router_audit_reads_the_passive_scope_note() {
    for (audience, audited, want) in
        [(Audience::Admin, false, true), (Audience::Admin, true, false), (Audience::Isp, false, false), (Audience::Landlord, false, false)]
    {
        assert_eq!(passive_scope_only(audience, audited), want, "{audience:?} audited={audited}");
    }
}
