//! The verdict of one tick from the paths that take part in it (`note_link`, `verdict_of_tick`).

use super::*;

use chrono::{Duration as CD, TimeZone, Utc};

type Seen = HashMap<String, chrono::DateTime<chrono::Utc>>;

/// The verdict of one tick and whether exactly one path takes part in it, as the live loop
/// decides both (`verdict_of_tick`): the alert, the headline, the advisor and the web read it.
fn tick_of(had: &mut Seen, at: chrono::DateTime<Utc>, wifi: PathState, eth: PathState, wifi_c: bool, eth_c: bool) -> (Verdict, bool) {
    let mut states = Vec::new();
    if note_link(had, "wlan0", IfaceRole::Wifi, wifi_c, at) {
        states.push(classify::VerdictPath::new(IfaceRole::Wifi, wifi));
    }
    if note_link(had, "eth0", IfaceRole::Ethernet, eth_c, at) {
        states.push(classify::VerdictPath::new(IfaceRole::Ethernet, eth));
    }
    let live = verdict_of_tick(&states, true);
    (live.verdict, live.one_path)
}

fn tick(had: &mut Seen, at: chrono::DateTime<Utc>, wifi: PathState, eth: PathState, wifi_c: bool, eth_c: bool) -> Verdict {
    tick_of(had, at, wifi, eth, wifi_c, eth_c).0
}

/// Task 0321 (architecture review 2, must): the one rule of "one path" that every surface
/// reads (`LiveVerdict::one_path`, ADR 0010 rule 3). Cases A and B of review 1.
#[test]
fn exactly_one_path_that_takes_part_gets_the_router_caveat() {
    use PathState::{LinkDown, Ok, WanDown};
    let at = |s: i64| t0() + CD::seconds(s);
    // Case A: Ethernet only; the Wi-Fi adapter never had carrier, so it takes no part.
    let mut had = Seen::new();
    assert_eq!(tick_of(&mut had, at(0), LinkDown, WanDown, false, true), (Verdict::SinglePath, true));
    assert_eq!(tick_of(&mut had, at(1), LinkDown, Ok, false, true), (Verdict::AllOk, true));
    // Case B: Wi-Fi alone after the cable was unplugged. Within the window the cable takes part
    // without link (no layer, still one comparable path); after it the Wi-Fi is alone.
    let mut had = Seen::new();
    assert_eq!(tick_of(&mut had, at(0), Ok, Ok, true, true), (Verdict::AllOk, false));
    assert_eq!(tick_of(&mut had, at(5), WanDown, LinkDown, true, false), (Verdict::SinglePath, true));
    assert_eq!(tick_of(&mut had, at(30), WanDown, LinkDown, true, false), (Verdict::SinglePath, true));
    // Two paths with link: no caveat, whatever the verdict.
    let mut had = Seen::new();
    assert_eq!(tick_of(&mut had, at(0), WanDown, Ok, true, true), (Verdict::WifiProblem, false));
    // No path takes part: no layer and no one-path fact.
    let mut had = Seen::new();
    assert_eq!(tick_of(&mut had, at(0), LinkDown, LinkDown, false, false), (Verdict::Unknown, false));
}

fn t0() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap()
}

#[test]
fn unused_ethernet_port_does_not_make_router_problem() {
    let mut had = Seen::new();
    assert_eq!(tick(&mut had, t0(), PathState::Ok, PathState::LinkDown, true, false), Verdict::AllOk);
    let v = tick(&mut had, t0() + CD::seconds(1), PathState::LinkDown, PathState::LinkDown, false, false);
    assert_eq!(v, Verdict::SinglePath);
}

#[test]
fn both_paths_had_link_and_lost_it_is_router_problem() {
    let mut had = Seen::new();
    assert_eq!(tick(&mut had, t0(), PathState::Ok, PathState::Ok, true, true), Verdict::AllOk);
    let v = tick(&mut had, t0() + CD::seconds(1), PathState::LinkDown, PathState::LinkDown, false, false);
    assert_eq!(v, Verdict::RouterProblem);
}

#[test]
fn cable_unplugged_long_before_wifi_drop_is_not_router_problem() {
    let mut had = Seen::new();
    tick(&mut had, t0(), PathState::Ok, PathState::Ok, true, true);
    tick(&mut had, t0() + CD::seconds(1), PathState::Ok, PathState::LinkDown, true, false);
    let v = tick(&mut had, t0() + CD::seconds(601), PathState::LinkDown, PathState::LinkDown, false, false);
    assert_ne!(v, Verdict::RouterProblem);
    assert_eq!(v, Verdict::SinglePath);
}

#[test]
fn cable_and_wifi_lost_three_seconds_apart_is_router_problem() {
    let mut had = Seen::new();
    tick(&mut had, t0(), PathState::Ok, PathState::Ok, true, true);
    tick(&mut had, t0() + CD::seconds(1), PathState::Ok, PathState::LinkDown, true, false);
    let v = tick(&mut had, t0() + CD::seconds(4), PathState::LinkDown, PathState::LinkDown, false, false);
    assert_eq!(v, Verdict::RouterProblem);
}

#[test]
fn reconnected_cable_counts_again() {
    let mut had = Seen::new();
    tick(&mut had, t0(), PathState::Ok, PathState::Ok, true, true);
    tick(&mut had, t0() + CD::seconds(600), PathState::Ok, PathState::LinkDown, true, false);
    tick(&mut had, t0() + CD::seconds(700), PathState::Ok, PathState::Ok, true, true);
    let v = tick(&mut had, t0() + CD::seconds(702), PathState::LinkDown, PathState::LinkDown, false, false);
    assert_eq!(v, Verdict::RouterProblem);
}

/// Task 0353 (follow-up of 0322): the verdict stays and the number of paths that take part
/// changes. The router caveat follows the tick without a verdict change (`publish` emits the
/// verdict-change event only for `Step::change`), and the track keeps the new fact.
#[test]
fn a_one_path_change_under_the_same_verdict_moves_the_caveat_without_a_verdict_change() {
    let proven = classify::GatewayEvidence { bad_ticks: 60, answered: 60, ..classify::GatewayEvidence::NONE };
    let wifi = classify::VerdictPath { role: IfaceRole::Wifi, state: PathState::IspDown, gateway: proven };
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
