//! Pack rules that read episodes: the times the asks may quote and the rows the table keeps
//! (task 0369), the Wi-Fi outages that can show a Wi-Fi-only fault (task 0298).

use super::*;
use crate::analyze::attribution::{Attribution, Finding};
use crate::analyze::{Episode, IfaceReport, Report, SessionResult};
use crate::model::{IfaceRole, IncidentOrigin, NetworkFingerprint, PathState, Verdict};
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
        part_proven: false,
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

/// The evidence of `eps` (newest first, as the pack lists them), each episode named by its index.
fn times(eps: &[Episode]) -> AskTimes<usize> {
    let mut by_start: Vec<(usize, Episode)> = eps.iter().cloned().enumerate().collect();
    by_start.sort_by(|a, b| a.1.time_order(&b.1));
    let (names, session): (Vec<usize>, Vec<Episode>) = by_start.into_iter().unzip();
    AskTimes::from_sessions([session.as_slice()], |_, e| names[session.iter().position(|x| std::ptr::eq(x, e)).unwrap()])
}

/// The times an ask shows (all of them), and its incident count.
fn shown(e: Option<&AskEvidence<usize>>) -> (Vec<usize>, u32) {
    e.map_or((vec![], 0), |e| (e.shown(usize::MAX).copied().collect(), e.incidents()))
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
    assert_eq!((shown(t.router()), shown(t.dns())), ((vec![1], 1), (vec![2, 6], 2)));
    assert!(t.line().is_none(), "an inconclusive line episode is no line time");
    assert_eq!(shown(t.isp()), (vec![0], 1), "without a line time the ISP ask quotes the upstream times");

    let with_line = times(&[ep(UpstreamProblem, 2, 10), ep(LineProblem, 1, 10)]);
    assert!(with_line.line().is_some());
    assert_eq!(shown(with_line.isp()), (vec![1], 1), "with a line time the ISP ask quotes only line times");
    assert_eq!(with_line.isp_incidents(), 2);
}

/// `e` on the Wi-Fi path.
fn on_wifi(mut e: Episode) -> Episode {
    (e.iface, e.role) = ("wlo1".into(), IfaceRole::Wifi);
    e
}

/// `e` moved `secs` later.
fn later(mut e: Episode, secs: i64) -> Episode {
    (e.start, e.end) = (e.start + Duration::seconds(secs), e.end + Duration::seconds(secs));
    e
}

/// `e` as an episode of `origin`, with our own speed test in it or not.
fn of_host(mut e: Episode, origin: IncidentOrigin, speedtest: bool) -> Episode {
    (e.origin, e.speedtest_active) = (origin, speedtest);
    e
}

/// The episodes (newest first) after the one-path correction: a one-path Wi-Fi episode overlaps
/// two line outages of the cable, and a session on the same network stayed up (task 0380).
fn reconciled() -> Vec<Episode> {
    use Verdict::LineProblem;
    let radio = on_wifi(one_path(later(ep(LineProblem, 10, 30), 40)));
    let mut hit = session(0, 8, &[IfaceRole::Ethernet, IfaceRole::Wifi], vec![ep(LineProblem, 10, 50), radio, ep(LineProblem, 11, 140)]);
    let mut up = session(0, 8, &[IfaceRole::Ethernet], vec![]);
    for (s, label) in [(&mut hit, "hit"), (&mut up, "up")] {
        s.label = label.into();
        s.network.gateway_mac = Some("00:00:5e:00:53:04".into());
        s.network.subnet = Some("192.0.2.0/24".into());
    }
    let sessions = [hit, up];
    let cmp = crate::compare::compare(sessions.to_vec(), &crate::compare::CompareOpts::default());
    let fixed = crate::compare::one_path::reconcile(&sessions, &cmp).expect("the one-path episode is corrected");
    let mut eps = fixed[0].report.episodes.clone();
    assert_eq!(eps[1].cause, Verdict::WifiProblem);
    eps.reverse();
    eps
}

/// Task 0176: an ask counts incidents and quotes the times of their episodes of its layer, from
/// one list. One outage on two paths is one incident with two times (`synthetic-dual-path`); a
/// line episode inside an incident named by another layer is no line incident and no line time
/// (review 2 of task 0176: `line_incidents.max(1)`).
#[test]
fn an_ask_counts_the_incidents_of_the_times_it_quotes() {
    use Verdict::*;
    // Name, the episodes (newest first), the ISP evidence (times, incidents), line evidence.
    type Row = (&'static str, Vec<Episode>, (Vec<usize>, u32), bool);
    let host = |e, origin, speedtest| of_host(e, origin, speedtest);
    let rows: [Row; 7] = [
        ("one outage on two paths", vec![on_wifi(ep(UpstreamProblem, 5, 10)), ep(UpstreamProblem, 5, 10)], (vec![0, 1], 1), false),
        (
            "two outages on two paths",
            vec![ep(LineProblem, 9, 10), on_wifi(ep(LineProblem, 9, 10)), ep(LineProblem, 1, 10)],
            (vec![1, 0, 2], 2),
            true,
        ),
        // The upstream episode is the longest: it names the incident; the line episode is not quoted.
        ("a line episode in an upstream incident", vec![ep(LineProblem, 5, 10), on_wifi(ep(UpstreamProblem, 5, 60))], (vec![1], 1), false),
        ("two outages apart", vec![ep(UpstreamProblem, 9, 10), ep(UpstreamProblem, 1, 10)], (vec![0, 1], 2), false),
        (
            "an outage of the host and one under our load",
            vec![
                host(ep(LineProblem, 9, 10), IncidentOrigin::Observer, false),
                host(ep(LineProblem, 1, 10), IncidentOrigin::Network, true),
            ],
            (vec![], 0),
            false,
        ),
        (
            "two one-path episodes regrouped into one incident",
            vec![on_wifi(one_path(ep(LineProblem, 5, 10))), one_path(ep(LineProblem, 5, 30))],
            (vec![0, 1], 1),
            true,
        ),
        // Task 0380: one incident with two line times, though the correction took one episode out.
        ("a one-path episode over two outages, reconciled", reconciled(), (vec![0, 2], 1), true),
    ];
    for (name, eps, want, line) in rows {
        let t = times(&eps);
        // The count that decides whether the ask applies is the count the ask text says (task 0380).
        let mut by_start = eps.clone();
        by_start.sort_by(|a, b| a.time_order(b));
        assert_eq!(LayerIncidents::from_sessions([by_start.as_slice()]).isp(), t.isp_incidents(), "{name}");
        assert_eq!(shown(t.isp()), want, "{name}");
        assert_eq!(t.line().is_some(), line, "{name}");
    }
}

/// Task 0176: 51 newer episodes of other layers do not push the one episode of a layer out of
/// its ask; each ask names its layer only with its times.
#[test]
fn the_oldest_episode_of_a_layer_stays_in_its_ask_behind_51_others() {
    use Verdict::*;
    let layers = [LineProblem, UpstreamProblem, RouterProblem, Dns];
    for wanted in layers {
        // Not the other ISP layer: the line evidence would take the place of the upstream one.
        let other = if wanted == RouterProblem { Dns } else { RouterProblem };
        let mut eps: Vec<Episode> = (0..51).rev().map(|i| ep(other, 10 + i, 10)).collect();
        eps.push(ep(wanted, 0, 10));
        let t = times(&eps);
        let pick = |v: Verdict| match v {
            LineProblem => t.line(),
            UpstreamProblem => t.isp(),
            RouterProblem => t.router(),
            _ => t.dns(),
        };
        assert_eq!(shown(pick(wanted)), (vec![51], 1), "{wanted:?}");
        assert_eq!(shown(pick(other)).1, 51, "{wanted:?}: {other:?}");
    }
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

/// A session from `from_h` to `to_h` hours after `t0` with paths of `roles` and the episodes `eps`.
fn session(from_h: i64, to_h: i64, roles: &[IfaceRole], eps: Vec<Episode>) -> SessionResult {
    let name = |role| if role == IfaceRole::Ethernet { "eth0" } else { "wlo1" };
    let iface = |&role: &IfaceRole| IfaceReport { iface: name(role).into(), role: Some(role), ticks: 100, ..Default::default() };
    let report = Report {
        from: Some(t0() + Duration::hours(from_h)),
        to: Some(t0() + Duration::hours(to_h)),
        ifaces: roles.iter().map(iface).collect(),
        episodes: eps,
        ..Default::default()
    };
    SessionResult {
        id: String::new(),
        label: String::new(),
        meta: None,
        network: NetworkFingerprint::default(),
        clock_synced: Some(true),
        clock_jumps: 0,
        gaps: vec![],
        report,
    }
}

/// A cable session from 0 to 8 h with no data from 2 to 3 h (review 0298 r1 f1).
fn gapped_cable() -> SessionResult {
    let mut s = session(0, 8, &[IfaceRole::Ethernet], vec![]);
    s.gaps = vec![(t0() + Duration::hours(2), t0() + Duration::hours(3))];
    s
}

/// `e` 30 minutes later.
fn half_past(mut e: Episode) -> Episode {
    (e.start, e.end) = (e.start + Duration::minutes(30), e.end + Duration::minutes(30));
    e
}

/// A network-caused Wi-Fi outage in `state`, `h` hours after `t0`.
fn wifi_ep(state: PathState, h: i64) -> Episode {
    let mut e = ep(Verdict::SinglePath, h * 60, 30);
    (e.iface, e.role, e.state, e.onset_state) = ("wlo1".into(), IfaceRole::Wifi, state, state);
    e
}

/// A one-path Wi-Fi outage in `state` that analyze named `cause`: `SinglePath` is its answer
/// when the router did not answer enough to prove a failure beyond it (ADR 0010).
fn alone_on_wifi(state: PathState, cause: Verdict) -> Episode {
    one_path(Episode { cause, ..wifi_ep(state, 1) })
}

/// `s` with a gateway MAC that ends with `last` as its network fingerprint.
fn on_lan(mut s: SessionResult, last: &str) -> SessionResult {
    s.network.gateway_mac = Some(format!("00:00:5e:00:53:0{last}"));
    s
}

/// `s` with a gateway address and subnet and no MAC: two such sessions are likely on one network.
fn likely_lan(mut s: SessionResult) -> SessionResult {
    (s.network.gateway_ip, s.network.subnet) = (Some([192, 0, 2, 1].into()), Some("192.0.2.0/24".into()));
    s
}

#[test]
fn only_a_wifi_outage_with_a_cable_measured_and_not_beyond_the_radio_can_be_wifi_only() {
    use IfaceRole::{Ethernet, Wifi};
    use PathState::*;
    let cable = || session(0, 8, &[Ethernet], vec![]);
    let unproven = |state| session(0, 8, &[Wifi], vec![alone_on_wifi(state, Verdict::SinglePath)]);
    let rows: [(&str, Vec<SessionResult>, u32); 21] = [
        ("cable session at that time", vec![cable(), session(0, 8, &[Wifi], vec![wifi_ep(LanDown, 1)])], 1),
        ("one dual-path session", vec![session(0, 8, &[Ethernet, Wifi], vec![wifi_ep(LinkDown, 1)])], 1),
        ("cable session over before", vec![cable(), session(7, 15, &[Wifi], vec![wifi_ep(LanDown, 12)])], 0),
        ("no cable ever", vec![session(0, 8, &[Wifi], vec![wifi_ep(LanDown, 1)])], 0),
        (
            "a cable path with no ticks",
            vec![session(0, 8, &[Wifi], vec![wifi_ep(LanDown, 1)]), {
                let mut s = cable();
                s.report.ifaces[0].ticks = 0;
                s
            }],
            0,
        ),
        ("ISP hop down: the gateway answered", vec![cable(), session(0, 8, &[Wifi], vec![wifi_ep(IspDown, 1)])], 0),
        ("internet down: the gateway answered", vec![cable(), session(0, 8, &[Wifi], vec![wifi_ep(WanDown, 1)])], 0),
        ("DNS down: the gateway answered", vec![cable(), session(0, 8, &[Wifi], vec![wifi_ep(DnsDown, 1)])], 0),
        ("inconclusive", vec![cable(), session(0, 8, &[Wifi], vec![inconclusive(wifi_ep(LanDown, 1))])], 0),
        ("cable gap at that time", vec![gapped_cable(), session(0, 8, &[Wifi], vec![half_past(wifi_ep(LanDown, 2))])], 0),
        ("cable gap at another time", vec![gapped_cable(), session(0, 8, &[Wifi], vec![wifi_ep(LanDown, 1)])], 1),
        // Task 0375: without a router answer the state is no proof. Then only a cable on the same
        // network can disprove it (ADR 0010 rule 4).
        ("internet down, not proven, same network", vec![on_lan(cable(), "a"), on_lan(unproven(WanDown), "a")], 1),
        ("ISP hop down, not proven, same network", vec![on_lan(cable(), "a"), on_lan(unproven(IspDown), "a")], 1),
        ("internet down, not proven, likely network", vec![likely_lan(cable()), likely_lan(unproven(WanDown))], 1),
        ("internet down, not proven, unknown network", vec![cable(), unproven(WanDown)], 0),
        ("ISP hop down, not proven, unknown network", vec![cable(), unproven(IspDown)], 0),
        ("internet down, not proven, other network", vec![on_lan(cable(), "b"), on_lan(unproven(WanDown), "a")], 0),
        (
            "the cable on the same network was measured at another time",
            vec![on_lan(session(7, 15, &[Ethernet], vec![]), "a"), cable(), on_lan(unproven(WanDown), "a")],
            0,
        ),
        (
            "its own cable path had no data then",
            vec![on_lan(session(0, 8, &[Ethernet, Wifi], vec![alone_on_wifi(WanDown, Verdict::SinglePath)]), "a")],
            0,
        ),
        (
            "internet down, proven",
            vec![on_lan(cable(), "a"), on_lan(session(0, 8, &[Wifi], vec![alone_on_wifi(WanDown, Verdict::UpstreamProblem)]), "a")],
            0,
        ),
        // `dns_down` needs an answer over the radio (ADR 0010, R4).
        ("DNS down, no layer", vec![cable(), session(0, 8, &[Wifi], vec![alone_on_wifi(DnsDown, Verdict::SinglePath)])], 0),
    ];
    for (name, sessions, want) in rows {
        assert_eq!(wifi_only_episodes(&sessions), want, "{name}");
    }
}

/// A one-path cable outage in `state` with no layer (`SinglePath`), `h` hours after `t0`.
fn cable_ep(state: PathState, h: i64) -> Episode {
    one_path(Episode { state, onset_state: state, ..ep(Verdict::SinglePath, h * 60, 30) })
}

/// `s` on the network of gateway MAC `…:0a`, the one network of [`the_cable_failed_too`].
fn on_a(s: SessionResult) -> SessionResult {
    on_lan(s, "a")
}

/// Task 0388 (review 0375 r2 f1): a Wi-Fi outage counts only when the cable stayed up at that
/// time. A cable session (A) and a Wi-Fi session (B) fail at 1 h; a third session (C) stays up,
/// so the comparison has no shared outage; A fails alone again at 3 h.
#[test]
fn a_wifi_outage_is_wifi_only_only_when_the_cable_stayed_up_at_that_time() {
    use IfaceRole::{Ethernet, Wifi};
    use PathState::*;
    let a = |state, eps: Vec<Episode>| on_a(session(0, 8, &[Ethernet], [vec![cable_ep(state, 3)], eps].concat()));
    let b = |e: Episode| on_a(session(0, 8, &[Wifi], vec![e]));
    let up = |role| on_a(session(0, 8, &[role], vec![]));
    let unproven = || alone_on_wifi(WanDown, Verdict::SinglePath);
    let host = |origin, speedtest| vec![of_host(cable_ep(LanDown, 1), origin, speedtest)];
    let corrected = || alone_on_wifi(WanDown, Verdict::WifiProblem);
    let rows: [(&str, Vec<SessionResult>, u32); 17] = [
        ("unproven internet down on both, C on Wi-Fi", vec![a(WanDown, vec![cable_ep(WanDown, 1)]), b(unproven()), up(Wifi)], 0),
        ("unproven internet down on both, C on a cable", vec![a(WanDown, vec![cable_ep(WanDown, 1)]), b(unproven()), up(Ethernet)], 0),
        ("LAN down on both, C on Wi-Fi", vec![a(LanDown, vec![cable_ep(LanDown, 1)]), b(wifi_ep(LanDown, 1)), up(Wifi)], 0),
        ("LAN down on both, C on a cable", vec![a(LanDown, vec![cable_ep(LanDown, 1)]), b(wifi_ep(LanDown, 1)), up(Ethernet)], 0),
        ("the cable failed only at another time", vec![a(WanDown, vec![]), b(unproven()), up(Wifi)], 1),
        ("LAN down, the cable failed only at another time", vec![a(LanDown, vec![]), b(wifi_ep(LanDown, 1)), up(Wifi)], 1),
        (
            "one dual-path session, both paths down",
            vec![session(0, 8, &[Ethernet, Wifi], vec![cable_ep(LanDown, 1), wifi_ep(LanDown, 1)])],
            0,
        ),
        // A cable outage of the host or of our own load is no network outage, but the cable did
        // not show that the network stayed up either: it disproves nothing at that time.
        ("the cable had a host outage then", vec![a(LanDown, host(IncidentOrigin::Observer, false)), b(wifi_ep(LanDown, 1))], 0),
        ("the cable had an outage of our load then", vec![a(LanDown, host(IncidentOrigin::Network, true)), b(wifi_ep(LanDown, 1))], 0),
        (
            "a host outage on one cable, another cable up",
            vec![a(LanDown, host(IncidentOrigin::Observer, false)), b(wifi_ep(LanDown, 1)), up(Ethernet)],
            1,
        ),
        ("an inconclusive cable outage then", vec![a(LanDown, vec![inconclusive(cable_ep(LanDown, 1))]), b(wifi_ep(LanDown, 1))], 0),
        // The cable was measured for a part of the Wi-Fi outage only.
        ("the cable session ends during it", vec![on_a(session(0, 1, &[Ethernet], vec![])), b(later(wifi_ep(LanDown, 1), -10))], 0),
        ("the cable session starts during it", vec![on_a(session(1, 8, &[Ethernet], vec![])), b(later(wifi_ep(LanDown, 1), -10))], 0),
        // Task 0388 r1 f1: a Wi-Fi outage that analyze or the comparison named `wifi_problem`.
        ("Wi-Fi corrected, cable up", vec![a(WanDown, vec![]), b(corrected()), up(Wifi)], 1),
        ("Wi-Fi corrected, cable LAN down not proven then", vec![a(WanDown, vec![cable_ep(LanDown, 1)]), b(corrected()), up(Wifi)], 0),
        ("Wi-Fi corrected, cable internet down then", vec![a(WanDown, vec![cable_ep(WanDown, 1)]), b(corrected()), up(Wifi)], 0),
        (
            "a Wi-Fi incident of one dual-path session",
            vec![session(0, 8, &[Ethernet, Wifi], vec![Episode { cause: Verdict::WifiProblem, ..wifi_ep(WanDown, 1) }])],
            1,
        ),
    ];
    for (name, sessions, want) in rows {
        assert_eq!(wifi_only_episodes(&sessions), want, "{name}");
    }
}

/// Task 0622: "the cable stayed up" is the rule of the comparison: the cable is itself proven up for 90 %
/// of the Wi-Fi outage (30 s from 1 h on). Each row: the times of a host outage of the cable and the
/// times without a measurement, in seconds from the start of the outage; then the answer when the cable
/// is of the same session, and when it is of another one (its clock can be 2 s off).
#[test]
fn the_cable_stayed_up_by_the_rule_of_the_comparison() {
    use IfaceRole::{Ethernet, Wifi};
    type Times = &'static [(i64, i64)];
    let time = |&(from, to): &(i64, i64)| (t0() + Duration::seconds(3600 + from), t0() + Duration::seconds(3600 + to));
    let outage = |span| {
        let (start, end) = time(span);
        Episode { start, end, ..of_host(cable_ep(PathState::LanDown, 1), IncidentOrigin::Observer, false) }
    };
    let rows: [(&str, Times, Times, u32, u32); 9] = [
        ("up all the time", &[], &[], 1, 1),
        ("a host blip of 1 s", &[(10, 11)], &[], 1, 1),
        ("a host outage of 4 s", &[(10, 14)], &[], 0, 0),
        ("no link for all of it", &[], &[(-5, 40)], 0, 0),
        ("one tick without a result", &[], &[(10, 11)], 1, 1),
        ("no link for 4 s", &[], &[(10, 14)], 0, 0),
        ("no link before and after", &[], &[(-90, -10), (50, 90)], 1, 1),
        ("no link for the first 2 s", &[], &[(-90, 2)], 1, 0),
        ("no link until 1 s before", &[], &[(-90, -1)], 1, 1),
    ];
    let mut wrong = Vec::new();
    for (name, outages, blanks, own, other) in rows {
        let hit = || wifi_ep(PathState::LanDown, 1);
        let with_cable = |roles: &[IfaceRole], eps: Vec<Episode>| {
            let mut s = session(0, 8, roles, [outages.iter().map(outage).collect(), eps].concat());
            s.report.ifaces[0].not_measured = blanks.iter().map(time).collect();
            s
        };
        let same = [with_cable(&[Ethernet, Wifi], vec![hit()])];
        let two = [with_cable(&[Ethernet], vec![]), session(0, 8, &[Wifi], vec![hit()])];
        let got = (wifi_only_episodes(&same), wifi_only_episodes(&two));
        if got != (own, other) {
            wrong.push(format!("{name}: got {got:?}, want {:?}", (own, other)));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Task 0399 (M15): the cable of another session with a polluted observer is no witness. The own
/// cable of one session stays: the report of that session judged it.
#[test]
fn the_cable_of_a_polluted_observer_disproves_nothing() {
    use crate::analyze::TrustLevel::{self, Caution, Polluted};
    use IfaceRole::{Ethernet, Wifi};
    let cable = |level: TrustLevel| {
        let mut s = session(0, 8, &[Ethernet], vec![]);
        s.report.observer_trust.level = level;
        s
    };
    let hit = || session(0, 8, &[Wifi], vec![wifi_ep(PathState::LanDown, 1)]);
    let mut dual = session(0, 8, &[Ethernet, Wifi], vec![wifi_ep(PathState::LanDown, 1)]);
    dual.report.observer_trust.level = Polluted;
    let rows = [
        ("a cautious cable", vec![cable(Caution), hit()], 1),
        ("a polluted cable", vec![cable(Polluted), hit()], 0),
        ("a polluted and a clean cable", vec![cable(Polluted), cable(Caution), hit()], 1),
        ("the own cable of a polluted session", vec![dual.clone()], 1),
        ("the own cable of a polluted session beside another one", vec![dual, cable(Caution)], 0),
    ];
    for (name, sessions, want) in rows {
        assert_eq!(wifi_only_episodes(&sessions), want, "{name}");
    }
}
