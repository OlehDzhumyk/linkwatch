//! Task 0220: recorded nl80211 `scan` messages through the parser and the state machine.

use super::super::netlink::tests::{nla, nlmsg};
use super::*;
use std::time::Duration;

const FAMILY: u16 = 0x1c;

/// One nl80211 multicast datagram as the kernel sends it: netlink header, genl header, attributes.
fn datagram(cmd: u8, ifindex: u32) -> Vec<u8> {
    let attrs = [nla(ATTR_IFINDEX, &ifindex.to_ne_bytes()), nla(ATTR_SCAN_FREQUENCIES, &nla(0, &2412u32.to_ne_bytes()))].concat();
    nlmsg(FAMILY, 0, 0, &[&[cmd, 1, 0, 0][..], &attrs].concat())
}

fn parse(buf: &[u8]) -> Vec<ScanEvent> {
    netlink::parse_messages(buf).unwrap().into_iter().filter_map(|m| parse_scan_msg(FAMILY, m)).collect()
}

#[derive(Clone, Copy)]
enum Step {
    /// Our scan thread triggers a scan on this index.
    Own(u32),
    /// The kernel refuses our trigger of this time (ms) on this index.
    Refused(u32, u64),
    /// A kernel message: command and index.
    Kernel(u8, u32),
}

/// A step or a check at a time in ms from the start of the row.
#[derive(Clone, Copy)]
enum At {
    Do(u64, Step),
    /// The scan state of the index at this time: `None` no scan, `Some(external)`.
    Expect(u64, u32, Option<bool>),
}

use At::{Do, Expect};
use Step::{Kernel, Own, Refused};
const START: u8 = CMD_TRIGGER_SCAN;
const RESULTS: u8 = CMD_NEW_SCAN_RESULTS;
const ABORTED: u8 = CMD_SCAN_ABORTED;
const MAX_MS: u64 = limits::EXTERNAL_SCAN_MAX_S.as_millis() as u64;

/// Runs the steps of each row on its own tracker.
fn check(rows: &[(&str, &[At])]) {
    for (name, steps) in rows {
        let mut tr = ScanTracker::default();
        for at in *steps {
            match *at {
                Do(ms, Own(ifx)) => tr.own_trigger(ifx, Duration::from_millis(ms)),
                Do(_, Refused(ifx, trigger)) => tr.trigger_refused(ifx, Duration::from_millis(trigger)),
                Do(ms, Kernel(cmd, ifx)) => {
                    for ev in parse(&datagram(cmd, ifx)) {
                        tr.on_event(ev, Duration::from_millis(ms));
                    }
                }
                Expect(ms, ifx, want) => assert_eq!(tr.state(ifx, Duration::from_millis(ms)), want, "{name}: at {ms} ms on {ifx}"),
            }
        }
    }
}

#[test]
fn scan_start_is_ours_only_near_our_trigger_and_a_lost_end_clears() {
    let rows: &[(&str, &[At])] = &[
        ("our trigger, start 50 ms later: ours", &[Do(0, Own(3)), Do(50, Kernel(START, 3)), Expect(1000, 3, Some(false))]),
        ("start 2 s after our trigger: ours", &[Do(0, Own(3)), Do(2000, Kernel(START, 3)), Expect(2500, 3, Some(false))]),
        ("start 3 s after our trigger: external", &[Do(0, Own(3)), Do(3000, Kernel(START, 3)), Expect(3500, 3, Some(true))]),
        ("no trigger of ours: external", &[Do(0, Kernel(START, 3)), Expect(100, 3, Some(true))]),
        ("results end the scan", &[Do(0, Kernel(START, 3)), Do(2600, Kernel(RESULTS, 3)), Expect(2700, 3, None)]),
        ("abort ends the scan", &[Do(0, Kernel(START, 3)), Do(900, Kernel(ABORTED, 3)), Expect(1000, 3, None)]),
        (
            "lost end: open up to the cap, closed after it",
            &[Do(0, Kernel(START, 3)), Expect(MAX_MS, 3, Some(true)), Expect(MAX_MS + 1, 3, None), Expect(MAX_MS + 5000, 3, None)],
        ),
        (
            "ours, then an external start before the end: external, closed by the end",
            &[
                Do(0, Own(3)),
                Do(100, Kernel(START, 3)),
                Expect(200, 3, Some(false)),
                Do(5000, Kernel(START, 3)),
                Expect(5100, 3, Some(true)),
                Do(7000, Kernel(RESULTS, 3)),
                Expect(7100, 3, None),
            ],
        ),
        (
            "two interfaces: separate state",
            &[
                Do(0, Kernel(START, 3)),
                Do(10, Own(4)),
                Do(60, Kernel(START, 4)),
                Expect(100, 3, Some(true)),
                Expect(100, 4, Some(false)),
                Do(2000, Kernel(RESULTS, 4)),
                Expect(2100, 3, Some(true)),
                Expect(2100, 4, None),
            ],
        ),
        (
            "end without a start: nothing; a later scan works",
            &[Do(0, Kernel(RESULTS, 3)), Expect(10, 3, None), Do(20, Own(3)), Do(30, Kernel(START, 3)), Expect(40, 3, Some(false))],
        ),
        ("other commands are not scan events", &[Do(0, Kernel(CMD_CONNECT, 3)), Expect(10, 3, None)]),
    ];
    check(rows);
}

/// Tasks 0539 f5 and 0593: one trigger that the kernel took makes one start ours.
#[test]
fn our_trigger_makes_only_the_first_start_ours_and_a_refused_one_none() {
    let rows: &[(&str, &[At])] = &[
        (
            "our scan, then a scan of another program within 2 s of our trigger: external",
            &[
                Do(0, Own(3)),
                Do(50, Kernel(START, 3)),
                Do(900, Kernel(RESULTS, 3)),
                Do(1500, Kernel(START, 3)),
                Expect(1600, 3, Some(true)),
            ],
        ),
        (
            "a second start in our scan within 2 s of our trigger: external",
            &[Do(0, Own(3)), Do(50, Kernel(START, 3)), Do(400, Kernel(START, 3)), Expect(500, 3, Some(true))],
        ),
        (
            "our triggers on two interfaces: each has its own start",
            &[
                Do(0, Own(3)),
                Do(10, Own(4)),
                Do(50, Kernel(START, 3)),
                Do(60, Kernel(START, 4)),
                Expect(100, 3, Some(false)),
                Expect(100, 4, Some(false)),
            ],
        ),
        (
            "a refused trigger, then a scan of another program: external",
            &[Do(0, Own(3)), Do(5, Refused(3, 0)), Do(500, Kernel(START, 3)), Expect(600, 3, Some(true))],
        ),
        (
            "a start between our trigger and its refusal: external",
            &[Do(0, Own(3)), Do(3, Kernel(START, 3)), Expect(4, 3, Some(false)), Do(5, Refused(3, 0)), Expect(600, 3, Some(true))],
        ),
        (
            "a refusal of an old trigger changes no scan of the new one",
            &[Do(0, Own(3)), Do(3000, Own(3)), Do(3010, Refused(3, 0)), Do(3050, Kernel(START, 3)), Expect(3100, 3, Some(false))],
        ),
    ];
    check(rows);
}

#[test]
fn parser_takes_only_scan_commands_of_nl80211() {
    let buf = [datagram(START, 3), datagram(RESULTS, 3), datagram(ABORTED, 7)].concat();
    assert_eq!(
        parse(&buf),
        vec![
            ScanEvent { ifindex: 3, edge: ScanEdge::Start },
            ScanEvent { ifindex: 3, edge: ScanEdge::End },
            ScanEvent { ifindex: 7, edge: ScanEdge::End },
        ]
    );
    let start = datagram(START, 3);
    let msgs = netlink::parse_messages(&start).unwrap();
    assert_eq!(parse_scan_msg(FAMILY + 1, msgs[0]), None, "another family");
    let no_index = nlmsg(FAMILY, 0, 0, &[START, 1, 0, 0]);
    assert_eq!(parse(&no_index), vec![], "no interface index");
    let truncated = nlmsg(FAMILY, 0, 0, &[START]);
    assert_eq!(parse(&truncated), vec![], "truncated: no panic");
}

/// Task 0825: "nothing arrived" is not an arrival without a scan event; the look at the paths needs the two apart.
#[test]
fn an_idle_receive_is_not_an_arrival_without_an_event() {
    let of = |got| events_of(FAMILY, got).unwrap();
    assert_eq!(of(Received::Idle), None);
    assert_eq!(of(Received::Overrun), Some(vec![]));
    assert_eq!(of(Received::Datagram(datagram(CMD_CONNECT, 3))), Some(vec![]));
    assert_eq!(of(Received::Datagram(datagram(START, 5))), Some(vec![ScanEvent { ifindex: 5, edge: ScanEdge::Start }]));
    assert!(events_of(FAMILY, Received::Datagram(vec![1; 20])).is_err(), "a datagram that does not parse");
}

#[test]
fn a_tick_counts_every_scan_open_in_it_also_one_that_ended() {
    let ms = Duration::from_millis;
    let mut tr = ScanTracker::default();
    // An external scan of 300 ms inside one tick, then our scan that ends in the next tick.
    tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::Start }, ms(1_200));
    tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::End }, ms(1_500));
    assert_eq!(tr.during(3, ms(1_000), ms(1_900)), Some(true), "a short scan inside the tick");
    assert_eq!(tr.during(3, ms(2_000), ms(2_900)), None, "the next tick: none");
    tr.own_trigger(3, ms(3_000));
    tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::Start }, ms(3_050));
    assert_eq!(tr.during(3, ms(3_000), ms(3_900)), Some(false), "ours");
    tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::End }, ms(4_400));
    assert_eq!(tr.during(3, ms(4_000), ms(4_900)), Some(false), "ours, ended in this tick");
    assert_eq!(tr.during(3, ms(5_000), ms(5_900)), None);
    assert_eq!(tr.during(4, ms(4_000), ms(4_900)), None, "another interface");
    // A lost end: open up to the cap after the start, closed after it.
    tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::Start }, ms(10_000));
    let cap = limits::EXTERNAL_SCAN_MAX_S;
    assert_eq!(tr.during(3, ms(10_000) + cap - ms(100), ms(10_000) + cap + ms(800)), Some(true));
    assert_eq!(tr.during(3, ms(10_000) + cap + ms(900), ms(10_000) + cap + ms(1_800)), None);
    tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::End }, ms(10_000) + cap + ms(2_000));
    assert_eq!(tr.during(3, ms(10_000) + cap + ms(1_900), ms(10_000) + cap + ms(2_800)), None, "a late end of a capped scan marks nothing");
}

/// Task 0539 f4: each closed scan of a tick counts, not only the last one.
#[test]
fn a_tick_with_two_closed_scans_keeps_the_external_one() {
    let ms = Duration::from_millis;
    let mut tr = ScanTracker::default();
    let scan = |tr: &mut ScanTracker, ifindex: u32, from: u64, to: u64| {
        tr.on_event(ScanEvent { ifindex, edge: ScanEdge::Start }, ms(from));
        tr.on_event(ScanEvent { ifindex, edge: ScanEdge::End }, ms(to));
    };
    scan(&mut tr, 3, 1_100, 1_300); // another program
    scan(&mut tr, 4, 1_200, 1_400); // the other radio, in the same tick
    tr.own_trigger(3, ms(1_400));
    tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::Start }, ms(1_450));
    tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::End }, ms(1_800));
    assert_eq!(tr.during(3, ms(1_000), ms(1_900)), Some(true), "the external scan of the tick, before ours");
    assert_eq!(tr.during(3, ms(1_400), ms(1_900)), Some(false), "a time with our scan only");
    assert_eq!(tr.during(3, ms(1_000), ms(1_900)), Some(true), "a read removes no scan: the survey reading looks further back");
    assert_eq!(tr.during(4, ms(1_000), ms(1_900)), Some(true), "the other radio has its own scan");
    assert_eq!(tr.during(3, ms(2_000), ms(2_900)), None, "the next tick");
    // Our trigger was refused after all: its closed scan was of another program.
    tr.trigger_refused(3, ms(1_400));
    assert_eq!(tr.during(3, ms(1_400), ms(1_900)), Some(true));
}

#[test]
fn old_closed_scans_are_dropped_and_the_last_one_stays() {
    let s = Duration::from_secs;
    let mut tr = ScanTracker::default();
    for i in 0..100 {
        tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::Start }, s(i * 10));
        tr.on_event(ScanEvent { ifindex: 3, edge: ScanEdge::End }, s(i * 10 + 2));
    }
    assert!(tr.closed[&3].len() <= 7, "one minute of scans, not a day: {}", tr.closed[&3].len());
    assert_eq!(tr.during(3, s(990), s(100_000)), Some(true), "a long survey period sees the last scan");
}
