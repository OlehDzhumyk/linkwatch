//! Router answers in turn (task 0816, ADR 0027): in one tick, a router answer on one failing path
//! counts for each failing path behind the same router. The rows are the state table H1 to H10 of
//! the task; each goes through the live classifiers and the analyzer (`two_path_evidence::check`).

use super::one_path_evidence::{FINE, LAN_DOWN, Tick, WAN_DOWN};
use super::two_path_evidence::{Case, FINE_NO_PING, LINE_DOWN, OPEN, check, in_outage};
use crate::analyze::attribution::Confidence::High;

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
