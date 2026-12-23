//! The verdict of one tick from the paths that take part in it: each sample goes through the path
//! step of the tick loop ([`PathSet::feed`], `VerdictMember` inside), then `verdict_of_tick`.

use super::*;
use crate::config::Classify;

use chrono::{Duration as CD, TimeZone, Utc};

/// A Wi-Fi and a wired path with debounce 1: each tick moves the debounced state.
fn paths() -> PathSet {
    let cfg = Classify { debounce_ticks: 1, ..Classify::default() };
    PathSet::new(&cfg, ["wlan0", "eth0"].into_iter(), t0())
}

/// A sample of `iface` whose instant state is `state`: `Ok`, `WanDown` (the gateway answers, the
/// internet does not) or `LinkDown` (no carrier).
fn sample(iface: &str, role: IfaceRole, state: PathState) -> Sample {
    let mut s = super::speedtest_tests::sample(iface, role, state == PathState::Ok);
    s.link.as_mut().expect("a read link").carrier = state != PathState::LinkDown;
    s
}

/// Task 0628, case 15 of platform-signals 4.5, live: the Wi-Fi fails while the cable has an unread link.
/// With lost probes the cable is no witness, also while its hold still shows the good state.
#[test]
fn a_cable_that_nobody_knows_is_no_witness_in_the_hold() {
    let verdict = |link: Option<()>, cable_answers: bool| {
        let mut set = paths();
        tick(&mut set, t0(), PathState::Ok, PathState::Ok);
        let (at, mut hop) = (t0() + CD::seconds(1), IspHop::new(None));
        set.begin_tick();
        set.feed(&mut hop, &mut sample("wlan0", IfaceRole::Wifi, PathState::WanDown), false, at);
        let mut eth = super::speedtest_tests::sample("eth0", IfaceRole::Ethernet, cable_answers);
        if link.is_none() {
            eth.link = None;
        }
        let fed = set.feed(&mut hop, &mut eth, false, at).expect("a path of the run");
        let live = set.tick().of_tick(true);
        (fed.debounced, live.verdict, live.one_path)
    };
    assert_eq!(verdict(Some(()), true), (PathState::Ok, Verdict::WifiProblem, false), "control: a good cable");
    assert_eq!(verdict(None, true), (PathState::Ok, Verdict::WifiProblem, false), "unread, the probes answer");
    assert_eq!(verdict(None, false), (PathState::Ok, Verdict::SinglePath, true), "unread, the probes fail: held `ok`");
}

/// The verdict of one tick and whether exactly one path takes part in it, as the live loop
/// decides both (`verdict_of_tick`): the alert, the headline, the advisor and the web read it.
fn tick_of(set: &mut PathSet, at: chrono::DateTime<Utc>, wifi: PathState, eth: PathState) -> (Verdict, bool) {
    let mut hop = IspHop::new(None);
    set.begin_tick();
    for (iface, role, want) in [("wlan0", IfaceRole::Wifi, wifi), ("eth0", IfaceRole::Ethernet, eth)] {
        let fed = set.feed(&mut hop, &mut sample(iface, role, want), false, at).expect("a path of the run");
        assert_eq!(fed.inst, want, "{iface} at {at}");
    }
    let live = set.tick().of_tick(true);
    (live.verdict, live.one_path)
}

fn tick(set: &mut PathSet, at: chrono::DateTime<Utc>, wifi: PathState, eth: PathState) -> Verdict {
    tick_of(set, at, wifi, eth).0
}

/// Task 0321 (architecture review 2, must): the one rule of "one path" that every surface
/// reads (`LiveVerdict::one_path`, ADR 0010 rule 3). Cases A and B of review 1.
#[test]
fn exactly_one_path_that_takes_part_gets_the_router_caveat() {
    use PathState::{LinkDown, Ok, WanDown};
    let at = |s: i64| t0() + CD::seconds(s);
    // Case A: Ethernet only; the Wi-Fi adapter never had carrier, so it takes no part.
    let mut set = paths();
    assert_eq!(tick_of(&mut set, at(0), LinkDown, WanDown), (Verdict::SinglePath, true));
    assert_eq!(tick_of(&mut set, at(1), LinkDown, Ok), (Verdict::AllOk, true));
    // Case B: Wi-Fi alone after the cable was unplugged. Within the window the cable takes part
    // without link (no layer, still one comparable path); after it the Wi-Fi is alone.
    let mut set = paths();
    assert_eq!(tick_of(&mut set, at(0), Ok, Ok), (Verdict::AllOk, false));
    assert_eq!(tick_of(&mut set, at(5), WanDown, LinkDown), (Verdict::SinglePath, true));
    assert_eq!(tick_of(&mut set, at(30), WanDown, LinkDown), (Verdict::SinglePath, true));
    // Two paths with link: no caveat, whatever the verdict.
    let mut set = paths();
    assert_eq!(tick_of(&mut set, at(0), WanDown, Ok), (Verdict::WifiProblem, false));
    // No path takes part: no layer and no one-path fact.
    let mut set = paths();
    assert_eq!(tick_of(&mut set, at(0), LinkDown, LinkDown), (Verdict::Unknown, false));
}

/// Task 0816 (ADR 0027): the router answer on the path fed last fills the silent tick of the path fed
/// first, in the same tick. The cable fails 20 s earlier and has no proof (2 of 30 ticks silent on both
/// sides); the Wi-Fi loses 2 of 10 ticks, one of them the last, and the cable has the answers.
#[test]
fn an_answer_on_a_path_fed_later_counts_in_the_same_tick() {
    let verdict = |cable_gateway: u8| {
        let (mut set, mut hop, mut live) =
            (PathSet::new(&Classify::default(), ["wlan0", "eth0"].into_iter(), t0()), IspHop::new(None), None);
        for i in 0..40 {
            set.begin_tick();
            for (iface, role, fails, silent) in
                [("wlan0", IfaceRole::Wifi, i >= 30, [33, 39].contains(&i)), ("eth0", IfaceRole::Ethernet, i >= 10, [12, 16].contains(&i))]
            {
                let mut s = super::speedtest_tests::sample(iface, role, !fails);
                if silent {
                    s.gw = Some(ProbeResult::fail("timeout"));
                }
                if iface == "eth0" {
                    s.link.as_mut().expect("a read link").gateway = Some(Ipv4Addr::new(192, 0, 2, cable_gateway));
                }
                set.feed(&mut hop, &mut s, false, t0() + CD::seconds(i)).expect("a path of the run");
            }
            live = Some(set.tick().of_tick(false));
        }
        let live = live.expect("a tick");
        (live.verdict, live.part_proven)
    };
    assert_eq!(verdict(1), (Verdict::UpstreamProblem, true));
    assert_eq!(verdict(2), (Verdict::RouterOrBeyond, false), "another router");
}

fn t0() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap()
}

#[test]
fn unused_ethernet_port_does_not_make_router_problem() {
    let mut set = paths();
    assert_eq!(tick(&mut set, t0(), PathState::Ok, PathState::LinkDown), Verdict::AllOk);
    let v = tick(&mut set, t0() + CD::seconds(1), PathState::LinkDown, PathState::LinkDown);
    assert_eq!(v, Verdict::SinglePath);
}

#[test]
fn both_paths_had_link_and_lost_it_is_router_problem() {
    let mut set = paths();
    assert_eq!(tick(&mut set, t0(), PathState::Ok, PathState::Ok), Verdict::AllOk);
    let v = tick(&mut set, t0() + CD::seconds(1), PathState::LinkDown, PathState::LinkDown);
    assert_eq!(v, Verdict::RouterProblem);
}

#[test]
fn cable_unplugged_long_before_wifi_drop_is_not_router_problem() {
    let mut set = paths();
    tick(&mut set, t0(), PathState::Ok, PathState::Ok);
    tick(&mut set, t0() + CD::seconds(1), PathState::Ok, PathState::LinkDown);
    let v = tick(&mut set, t0() + CD::seconds(601), PathState::LinkDown, PathState::LinkDown);
    assert_ne!(v, Verdict::RouterProblem);
    assert_eq!(v, Verdict::SinglePath);
}

#[test]
fn cable_and_wifi_lost_three_seconds_apart_is_router_problem() {
    let mut set = paths();
    tick(&mut set, t0(), PathState::Ok, PathState::Ok);
    tick(&mut set, t0() + CD::seconds(1), PathState::Ok, PathState::LinkDown);
    let v = tick(&mut set, t0() + CD::seconds(4), PathState::LinkDown, PathState::LinkDown);
    assert_eq!(v, Verdict::RouterProblem);
}

#[test]
fn reconnected_cable_counts_again() {
    let mut set = paths();
    tick(&mut set, t0(), PathState::Ok, PathState::Ok);
    tick(&mut set, t0() + CD::seconds(600), PathState::Ok, PathState::LinkDown);
    tick(&mut set, t0() + CD::seconds(700), PathState::Ok, PathState::Ok);
    let v = tick(&mut set, t0() + CD::seconds(702), PathState::LinkDown, PathState::LinkDown);
    assert_eq!(v, Verdict::RouterProblem);
}

/// Task 0353 (follow-up of 0322): the verdict stays and the number of paths that take part
/// changes. The router caveat follows the tick without a verdict change (`publish` emits the
/// verdict-change event only for `Step::change`), and the track keeps the new fact.
#[test]
fn a_one_path_change_under_the_same_verdict_moves_the_caveat_without_a_verdict_change() {
    let proven = classify::GatewayEvidence { bad_ticks: 60, answered: 60, ..classify::GatewayEvidence::NONE };
    let wifi = classify::VerdictPath { role: IfaceRole::Wifi, state: PathState::IspDown, gateway: proven, blind: false };
    let both = [wifi, classify::VerdictPath { role: IfaceRole::Ethernet, ..wifi }];
    let alone = [wifi];
    let (on_time, late) = (Late::default(), Late { overrun: true, after_long_run: false });
    let mut track = VerdictTrack::new(3, 600, t0());
    let mut step = |paths: &[classify::VerdictPath], late: Late, s: i64| {
        let of_tick = verdict_of_tick(paths, true);
        let got = track.step(of_tick, of_tick.verdict, late, TickClass::Evidence, t0() + CD::seconds(s));
        (got.live.verdict, got.live.router_not_excluded(), got.change.is_some())
    };
    // Three ticks of evidence confirm the outage of the line, seen by both paths.
    assert_eq!(step(&both, on_time, 0), (Verdict::LineProblem, false, true));
    step(&both, on_time, 1);
    step(&both, on_time, 2);
    for (paths, caveat, at) in [(&alone[..], true, 3), (&both[..], false, 5)] {
        assert_eq!(step(paths, on_time, at), (Verdict::LineProblem, caveat, false), "tick {at}");
        // A late tick shows what the track keeps, which `publish` puts in the snapshot.
        assert_eq!(step(&[], late, at + 1), (Verdict::LineProblem, caveat, false), "late tick after {at}");
    }
}
