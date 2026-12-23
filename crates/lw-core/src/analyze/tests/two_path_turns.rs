//! Router answers in turn (task 0816, ADR 0027): in one tick, a router answer on one failing path
//! counts for each failing path behind the same router. The rows are the state table H1 to H10 of
//! the task; each goes through the live classifiers and the analyzer (`two_path_evidence::check`).

use super::one_path_evidence::{FINE, LAN_DOWN, Tick, WAN_DOWN};
use super::two_path_evidence::{Case, FINE_NO_PING, LINE_DOWN, OPEN, check, in_outage};
use crate::analyze::attribution::Confidence::{High, Low};

/// The line is down, and no path proves alone that the router answered.
const TURNS: Case = Case { live: "line_part", offline: ("line_problem", High), report: "line_part", ..OPEN };

/// Path `p` fails as `bad` in the outage and gets no answer at all in the ticks of `lost`.
fn weak(i: i64, lost: bool, bad: Tick) -> Option<Tick> {
    in_outage(i, if lost { LAN_DOWN } else { bad }, FINE)
}

/// One of ten router replies of path `p` is lost, in other ticks on each path.
fn turn(p: usize, i: i64) -> bool {
    i % 10 == 3 * p as i64
}

#[test]
fn answers_of_one_router_in_turn_prove_it_for_each_failing_path() {
    check(&[
        Case { name: "H1 the line, losses in different ticks", tick: |p, i| weak(i, turn(p, i), LINE_DOWN), ..TURNS },
        Case {
            name: "H1 the internet, losses in different ticks",
            tick: |p, i| weak(i, turn(p, i), WAN_DOWN),
            live: "internet_part",
            offline: ("internet_problem", High),
            report: "internet_part",
            ..OPEN
        },
        // The hop answered on one path, so the line works.
        Case {
            name: "H1 the ISP hop answers on the Wi-Fi only",
            tick: |p, i| weak(i, turn(p, i), if p == 0 { WAN_DOWN } else { LINE_DOWN }),
            live: "internet_part",
            offline: ("internet_problem", High),
            report: "internet_part",
            ..OPEN
        },
        Case {
            name: "H4 the Wi-Fi goes through an access point of the same router",
            tick: |p, i| weak(i, if p == 0 { i % 10 < 2 } else { i % 10 == 5 }, LINE_DOWN),
            ..TURNS
        },
        Case {
            name: "H8 the cable starts to fail 50 s later",
            tick: |p, i| if p == 1 && i < 150 { Some(FINE) } else { weak(i, turn(p, i), LINE_DOWN) },
            ..TURNS
        },
        Case { name: "H10 three paths, one router", paths: 3, tick: |p, i| weak(i, turn(p, i), LINE_DOWN), ..TURNS },
        Case {
            name: "H10 three paths, the third has another router",
            paths: 3,
            gateway: |p| if p == 2 { 9 } else { 1 },
            tick: |p, i| weak(i, turn(p, i), LINE_DOWN),
            ..TURNS
        },
    ]);
}

#[test]
fn an_answer_that_says_nothing_about_the_tick_of_the_other_path_does_not_count() {
    check(&[
        // The router hangs: no path has an answer in the last half. It never answers ping, so the
        // state stays beyond the router.
        Case {
            name: "control: the router hangs in the last half",
            tick: |p, i| {
                let bad = if i < 200 && !turn(p, i) { Tick { net: false, ..FINE_NO_PING } } else { LAN_DOWN };
                in_outage(i, bad, FINE_NO_PING)
            },
            ..OPEN
        },
        Case { name: "H2 losses in the same ticks", tick: |_, i| weak(i, i % 10 == 0, LINE_DOWN), ..OPEN },
        Case {
            name: "H5 the radio of the router hangs, the cable loses 10 %",
            tick: |p, i| if p == 0 { in_outage(i, LAN_DOWN, FINE_NO_PING) } else { weak(i, turn(p, i), LINE_DOWN) },
            ..OPEN
        },
        Case {
            name: "H6 the paths have different gateways",
            gateway: |p| 1 + p as u8,
            tick: |p, i| weak(i, turn(p, i), LINE_DOWN),
            ..OPEN
        },
        Case {
            name: "H7 each path works in the ticks that the other one loses",
            tick: |p, i| if turn(1 - p, i) { Some(FINE) } else { weak(i, turn(p, i), LINE_DOWN) },
            ..OPEN
        },
        Case {
            name: "H9 our speed test runs on the path that has the only answer",
            speed: |p, i| turn(1 - p, i),
            tick: |p, i| weak(i, turn(p, i), LINE_DOWN),
            ..OPEN
        },
        Case {
            name: "H10 three paths, three routers",
            paths: 3,
            gateway: |p| 1 + p as u8,
            tick: |p, i| weak(i, turn(p, i), LINE_DOWN),
            ..OPEN
        },
    ]);
}

/// The line is down and path `p` loses 10 % of the router replies, in turn with the other path.
fn line_in_turn(p: usize, i: i64) -> Tick {
    if turn(p, i) { LAN_DOWN } else { LINE_DOWN }
}

/// Review r1 f1: the ticks of a short outage are no proof for a longer outage of another path.
#[test]
fn a_short_outage_does_not_prove_the_layer_of_a_long_one() {
    check(&[
        Case {
            name: "r1 E: the router is silent for 140 s, then the line is down for 160 s; the Wi-Fi has link only then",
            tick: |p, i| match i {
                0..150 if p == 0 => None,
                0..10 => Some(FINE_NO_PING),
                10..150 => Some(LAN_DOWN),
                150..310 => Some(line_in_turn(p, i)),
                _ => Some(FINE),
            },
            ..OPEN
        },
        Case {
            name: "r1 A: a start in a router hang of 297 s, the Wi-Fi comes for the last 3 s",
            tick: |p, i| match i {
                0..297 => (p == 1).then_some(LAN_DOWN),
                297..300 => Some(if p == 0 { LAN_DOWN } else { LINE_DOWN }),
                _ => Some(FINE),
            },
            offline_cable: Some(("single_path", Low)),
            report: "single_incidents",
            ..OPEN
        },
        Case {
            name: "r1 F: as A with the ISP hop seen, 20 of 290 s have an answer",
            tick: |p, i| match i {
                0..10 => (p == 1).then_some(FINE_NO_PING),
                10..280 => (p == 1).then_some(LAN_DOWN),
                280..300 => Some(if p == 0 { LAN_DOWN } else { LINE_DOWN }),
                _ => Some(FINE),
            },
            offline_cable: Some(("single_path", Low)),
            report: "single_incidents",
            ..OPEN
        },
    ]);
}

/// Review r1 f2 and f3: the sentence and the layer come from real answers of the ISP hop.
#[test]
fn the_isp_hop_speaks_only_where_it_has_a_result() {
    check(&[
        Case {
            name: "r1 f2: the cable has all router answers and a silent hop, the hop answers on the weak Wi-Fi",
            tick: |p, i| if p == 0 { weak(i, turn(p, i), WAN_DOWN) } else { in_outage(i, LINE_DOWN, FINE) },
            ..TURNS
        },
        Case {
            name: "r1 f3: the line, the Wi-Fi has no hop result in the outage",
            tick: |p, i| weak(i, turn(p, i), LINE_DOWN),
            no_hop: |p, i| p == 0 && i >= 100,
            ..TURNS
        },
        Case {
            name: "r1 f3: no path has a hop result in the outage",
            tick: |p, i| weak(i, turn(p, i), LINE_DOWN),
            no_hop: |_, i| i >= 100,
            live: "upstream_part",
            offline: ("upstream_problem", High),
            report: "upstream_part",
            ..OPEN
        },
        // Live knows the hop of now; the report knew no hop in most of the outage (ADR 0027).
        Case {
            name: "r2 f5: a start in the line outage, the hop answers for the first time in the last 3 s",
            tick: |p, i| match i {
                0..200 if turn(p, i) => Some(LAN_DOWN),
                0..197 => Some(LINE_DOWN),
                197..200 => Some(WAN_DOWN),
                _ => Some(FINE),
            },
            live: "internet_part",
            offline: ("upstream_problem", High),
            report: "upstream_part",
            ..OPEN
        },
        // The hop answers of the first 10 s are no answer for an outage of the line.
        Case {
            name: "r2 f7: 10 s without internet, then 190 s without the line",
            tick: |p, i| weak(i, turn(p, i), if i < 110 { WAN_DOWN } else { LINE_DOWN }),
            ..TURNS
        },
    ]);
}
