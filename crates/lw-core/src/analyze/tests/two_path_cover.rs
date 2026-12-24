//! A path with a short outage beside a path with a longer one (task 0819, ADR 0027): the short one
//! names the layer only when its router answers cover the longer outage. The rows are the state
//! table H1 to H11 of the task; each goes through the live classifiers and the analyzer
//! (`two_path_evidence::check`).
//!
//! The router never answers ping on the Wi-Fi, the path with the long outage. So a dead router and a
//! dead line give the same ticks there, and only the cable can tell them apart.

use super::one_path_evidence::{FINE, LAN_DOWN, Tick, WAN_DOWN};
use super::two_path_evidence::{Case, FINE_NO_PING, LINE_DOWN, OPEN, check};
use crate::analyze::attribution::Confidence::{High, Low, Medium};

/// The cable proves the line for the Wi-Fi.
const LINE: Case = Case { live: "line_part", offline: ("line_problem", High), report: "line_part", ..OPEN };
/// The cable fails in less than half of the outage of the Wi-Fi, and has no link in the rest: the report
/// compares the episode of the Wi-Fi with no path.
const SHORT: Case =
    Case { offline: ("single_path", Low), offline_rest: Some(("router_or_beyond", Medium)), report: "single_incidents", ..OPEN };

/// As [`SHORT`], and the cable loses its link in the outage: it failed too, so it is a second witness.
const SHORT_THEN_NO_LINK: Case = Case { offline: ("single_path", High), ..SHORT };

/// The outage of the Wi-Fi: 300 s.
const LONG: std::ops::Range<i64> = 50..350;

/// The Wi-Fi: no answer at all in [`LONG`].
fn wifi(i: i64) -> Option<Tick> {
    Some(if LONG.contains(&i) { LAN_DOWN } else { FINE_NO_PING })
}

/// The cable fails as `LINE_DOWN` from `FROM` to `TO` and has no link before the end of [`LONG`] else.
fn part<const FROM: i64, const TO: i64>(p: usize, i: i64) -> Option<Tick> {
    match p {
        0 => wifi(i),
        _ if (FROM..TO).contains(&i) => Some(LINE_DOWN),
        _ => (i >= LONG.end).then_some(FINE),
    }
}

/// The cable notices the line outage of the Wi-Fi `LATE` s later, and both recover together.
fn late<const LATE: i64>(p: usize, i: i64) -> Option<Tick> {
    if p > 0 && i < LONG.start + LATE { Some(FINE) } else { part::<50, 350>(p, i) }
}

/// H1: the part is 1 %, 20 %, 50 % and 100 % of the outage of the Wi-Fi, at its start, in its
/// middle and at its end. The live headline is read at the last tick of the part.
#[test]
fn a_short_part_of_a_long_outage_names_no_layer() {
    check(&[
        // At the end of the part the two outages are equally long: so far the answers cover all.
        Case { name: "H1 1 % at the start", tick: part::<50, 53>, live_at: Some(52), live: "line_part", ..SHORT_THEN_NO_LINK },
        Case { name: "H1 1 % in the middle", tick: part::<199, 202>, live_at: Some(201), ..SHORT_THEN_NO_LINK },
        Case { name: "H1 1 % at the end", tick: part::<347, 350>, ..SHORT },
        Case { name: "H1 20 % at the start", tick: part::<50, 110>, live_at: Some(109), live: "line_part", ..SHORT_THEN_NO_LINK },
        Case { name: "H1 20 % in the middle", tick: part::<170, 230>, live_at: Some(229), ..SHORT_THEN_NO_LINK },
        Case { name: "H1 20 % at the end", tick: part::<290, 350>, ..SHORT },
        Case { name: "H1 50 % at the start", tick: part::<50, 200>, live_at: Some(199), live: "line_part", ..OPEN },
        Case { name: "H1 50 % in the middle", tick: part::<125, 275>, live_at: Some(274), ..OPEN },
        Case { name: "H1 50 % at the end", tick: part::<200, 350>, ..OPEN },
        Case { name: "H1 100 %", tick: part::<50, 350>, ..LINE },
    ]);
}

/// The case of the brief: a start in a router hang of 297 s, then the Wi-Fi fails for 3 ticks with a
/// router answer in each. The answers cover 1 % of the outage of the cable.
#[test]
fn three_answers_at_the_end_of_a_router_hang_name_no_layer() {
    let hang = |p: usize, i: i64| match i {
        0..297 => (p == 1).then_some(LAN_DOWN),
        297..300 => Some(if p == 1 { LAN_DOWN } else { LINE_DOWN }),
        _ => Some(if p == 1 { FINE_NO_PING } else { FINE }),
    };
    let roles = Case { offline: OPEN.offline, offline_rest: Some(("single_path", Low)), ..SHORT };
    check(&[Case { name: "a start in a router hang of 297 s", tick: hang, ..roles }]);
}

/// The control: a usual line outage, which the cable notices some seconds later. The layer and the
/// confidence stay.
#[test]
fn a_line_outage_that_one_path_notices_later_keeps_its_layer() {
    check(&[
        Case { name: "control: 5 s later", tick: late::<5>, ..LINE },
        Case { name: "H7 1 tick later", tick: late::<1>, ..LINE },
        Case { name: "H7 3 ticks later", tick: late::<3>, ..LINE },
        Case { name: "30 s later", tick: late::<30>, ..LINE },
        Case {
            name: "5 s later, 25 s in all",
            tick: |p, i| if i < 75 { late::<5>(p, i) } else { Some(if p == 0 { FINE_NO_PING } else { FINE }) },
            ..LINE
        },
        // The proof on the longest outage is the same as before: the short one adds nothing.
        Case {
            name: "the longest outage has the proof, the short one too",
            tick: |p, i| Some(if (if p == 0 { 50..350 } else { 200..350 }).contains(&i) { LINE_DOWN } else { FINE }),
            live: "line",
            report: "line",
            ..LINE
        },
    ]);
}

#[test]
fn only_answers_inside_the_long_outage_cover_it() {
    check(&[
        // Live, the second outage counts alone. In the report the two parts cover 80 % of the time, but each
        // of them only 40 %.
        Case {
            name: "H2 two short outages of the cable in one long outage of the Wi-Fi",
            tick: |p, i| if p == 1 && (170..230).contains(&i) { None } else { part::<50, 350>(p, i) },
            ..OPEN
        },
        Case { name: "H3 a hang of 150 s, then the router is back and the line is down", tick: |p, i| part::<200, 350>(p, i), ..OPEN },
        // The router hangs: no path has an answer, and the cable has the proof for no tick after 200 s.
        Case {
            name: "H4 the line for 150 s, then a hang",
            tick: |p, i| if p == 1 && (200..350).contains(&i) { Some(LAN_DOWN) } else { part::<50, 350>(p, i) },
            live: "mixed",
            offline: ("mixed", High),
            report: "mixed",
            ..OPEN
        },
        // The cable recovers at 150 s and the Wi-Fi fails on: the 98 answers of the cable are 98 % of the
        // ticks of the Wi-Fi, but only 50 of them are in its outage.
        Case {
            name: "the outage of the cable starts 48 s before the one of the Wi-Fi",
            tick: |p, i| {
                Some(match (p, i) {
                    (1, 52..150) => LINE_DOWN,
                    (1, _) => FINE,
                    (_, 100..200) => LAN_DOWN,
                    _ => FINE_NO_PING,
                })
            },
            live_at: Some(149),
            live: "line_part",
            ..OPEN
        },
        // The 95 answers of the cable are 95 % of the ticks of the Wi-Fi, but only 55 are in its outage.
        Case {
            name: "the outage of the cable ends 40 s after the one of the Wi-Fi",
            tick: |p, i| {
                Some(match (p, i) {
                    (1, 145..240) => LINE_DOWN,
                    (1, _) => FINE,
                    (_, 100..200) => LAN_DOWN,
                    _ => FINE_NO_PING,
                })
            },
            live_at: Some(199),
            ..OPEN
        },
        // Two silent outages of 100 s: the cable covers 90 % of the first one and 50 % of the second one.
        // At 189 s the second one is still short, so live has the layer.
        Case {
            name: "two longest outages, the cable covers one of them",
            paths: 3,
            tick: |p, i| {
                Some(match (p, i) {
                    (1, 100..190) => LINE_DOWN,
                    (1, _) => FINE,
                    (0, 100..200) | (2, 140..240) => LAN_DOWN,
                    _ => FINE_NO_PING,
                })
            },
            live_at: Some(189),
            live: "line_part",
            ..OPEN
        },
    ]);
}

#[test]
fn three_paths_and_two_routers_keep_the_rule() {
    check(&[
        Case { name: "H5 two short paths with a router answer at the end of a long outage", paths: 3, tick: part::<290, 350>, ..SHORT },
        Case { name: "H5 control: the two paths notice it 5 s later", paths: 3, tick: late::<5>, ..LINE },
        Case { name: "H6 the short path has another router", gateway: |p| 1 + p as u8, tick: part::<200, 350>, ..OPEN },
        Case { name: "H6 control: another router, 5 s later", gateway: |p| 1 + p as u8, tick: late::<5>, ..LINE },
        // The router of the first two paths hangs. The two paths of the second router prove for the whole
        // time that the internet behind it fails: two routers that stop at the same second are less
        // probable than one fault behind both.
        Case {
            name: "H11 two routers with two paths each, equal lengths",
            paths: 4,
            gateway: |p| 1 + p as u8 / 2,
            tick: |p, i| match (LONG.contains(&i), p) {
                (true, 0 | 1) => Some(LAN_DOWN),
                (true, _) => Some(if i % 10 == p as i64 { LAN_DOWN } else { WAN_DOWN }),
                _ => Some(if p < 2 { FINE_NO_PING } else { FINE }),
            },
            live: "internet_part",
            offline: ("internet_problem", High),
            report: "internet_part",
            ..OPEN
        },
    ]);
}

#[test]
fn a_restart_and_our_own_load_change_only_the_counted_ticks() {
    check(&[
        // The new run never saw the ISP hop, and counts only its own 200 ticks.
        Case { name: "H8 a restart in the outage", restart: Some(150), tick: late::<5>, live: "upstream_part", ..LINE },
        Case { name: "H8 a restart in the outage, the cable fails in the last 50 s", restart: Some(150), tick: part::<300, 350>, ..SHORT },
        Case {
            name: "H9 our speed test on the cable in 20 % of the outage",
            speed: |p, i| p == 1 && (100..160).contains(&i),
            tick: late::<5>,
            ..LINE
        },
        // The cable has counted ticks for half of the outage only.
        Case {
            name: "H9 our speed test on the cable in 50 % of the outage",
            speed: |p, i| p == 1 && (100..250).contains(&i),
            tick: late::<5>,
            ..OPEN
        },
    ]);
}

/// Only a real answer of the ISP hop says that the line works.
#[test]
fn a_path_without_a_hop_result_does_not_name_the_internet() {
    const NOT_SEEN: Case = Case { live: "upstream_part", offline: ("upstream_problem", High), report: "upstream_part", ..OPEN };
    const INTERNET: Case = Case { live: "internet_part", offline: ("internet_problem", High), report: "internet_part", ..OPEN };
    check(&[
        Case {
            name: "H10 the path with the proof has no hop result",
            no_hop: |p, i| p == 1 && LONG.contains(&i),
            tick: part::<50, 350>,
            ..NOT_SEEN
        },
        Case {
            name: "H10 both have the proof, one hop result is missing: the other path names the line",
            no_hop: |p, i| p == 1 && LONG.contains(&i),
            tick: |_, i| Some(if LONG.contains(&i) { LINE_DOWN } else { FINE }),
            live: "line",
            report: "line",
            ..LINE
        },
        // Live knows the hop of now, the report knew no hop in most of the outage.
        Case {
            name: "H10 the hop becomes known in the last 50 s of the outage",
            no_hop: |_, i| i < 300,
            tick: |p, i| match (p, i) {
                (1, 300..350) => Some(WAN_DOWN),
                _ => part::<50, 350>(p, i),
            },
            live: "internet_part",
            ..NOT_SEEN
        },
        Case {
            name: "control: the hop answers",
            tick: |p, i| if p == 1 && LONG.contains(&i) { Some(WAN_DOWN) } else { part::<50, 350>(p, i) },
            ..INTERNET
        },
        // Round 2 of 0816, f4: the hop answered in 10 of 200 ticks, and has no result in the others.
        Case {
            name: "H11 answers in turn, 10 s without internet, then 190 s without the line and without a hop result on the Wi-Fi",
            no_hop: |p, i| p == 0 && (160..350).contains(&i),
            tick: |p, i| match i {
                150..350 if i % 10 == 3 * p as i64 => Some(LAN_DOWN),
                150..160 => Some(WAN_DOWN),
                160..350 => Some(LINE_DOWN),
                _ => Some(FINE),
            },
            ..LINE
        },
    ]);
}

/// The hop answered in a part of the outage, also in most of it. No sentence says that it was not seen,
/// and none names a share of the time (review of 0819, r1 f1 and r2 f1).
#[test]
fn a_hop_that_answered_in_a_part_of_the_outage_is_not_called_unseen() {
    const UPSTREAM: Case = Case { live: "upstream", offline: ("upstream_problem", High), report: "upstream", ..OPEN };
    const START_THEN_DNS: Case =
        Case { tick: |_, i| Some(if i < 40 { LINE_DOWN } else { FINE }), no_dns: |_, i| (40..140).contains(&i), ..UPSTREAM };
    let no_internet = |_: usize, i: i64| Some(if (100..300).contains(&i) { WAN_DOWN } else { FINE });
    check(&[
        Case {
            name: "the hop answers for 99 s, then its probe fails on the host for 101 s",
            no_hop: |_, i| (199..300).contains(&i),
            tick: no_internet,
            ..UPSTREAM
        },
        // Live, the hop answers at the moment of the sentence.
        Case {
            name: "the hop probe fails on the host for 101 s, then the hop answers for 99 s",
            no_hop: |_, i| (100..201).contains(&i),
            tick: no_internet,
            ..UPSTREAM
        },
        // The hop answers in 100 of the 140 bad ticks, and the internet too: the sentence blames neither.
        Case { name: "r2 f1: a start in a WAN outage of 40 s, then only DNS fails for 100 s", live: "dns", ..START_THEN_DNS },
        Case {
            name: "r2 f1: the same with one path",
            paths: 1,
            live: "single_dns",
            offline: ("upstream_problem", Low),
            report: "single_upstream",
            ..START_THEN_DNS
        },
        Case {
            name: "r2 f1: the same, the router answers no ping on the Wi-Fi",
            tick: |p, i| match (p, i) {
                (0, 0..40) => Some(LAN_DOWN),
                (0, _) => Some(FINE_NO_PING),
                _ => (START_THEN_DNS.tick)(p, i),
            },
            live: "dns",
            report: "upstream_part",
            ..START_THEN_DNS
        },
    ]);
}

/// One path alone: the same rule of the hop answer.
#[test]
fn one_path_without_a_hop_result_does_not_name_the_internet() {
    check(&[Case {
        name: "one path, no hop result",
        paths: 1,
        no_hop: |_, i| LONG.contains(&i),
        tick: |_, i| Some(if LONG.contains(&i) { LINE_DOWN } else { FINE }),
        live: "single_upstream",
        offline: ("upstream_problem", Low),
        report: "single_upstream",
        ..OPEN
    }]);
}
