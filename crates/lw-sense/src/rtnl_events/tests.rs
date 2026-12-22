//! A fake rtnetlink byte stream in, recorded changes out. The rows follow the state table of the
//! module documentation. Addresses are from the documentation ranges, MACs are local ones.

use super::*;
use crate::model::{IpFamily, RtnlChange, RtnlEvent};
use crate::wifi::netlink::tests::{nla, nlmsg};
use std::collections::VecDeque;

use RtnlChange::*;

const ETH: i32 = 2;
const OTHER: i32 = 3;
const UP: u32 = 0x1;
const LOWER_UP: u32 = 0x1_0000;
const SEC: u64 = 1_000_000_000;
const GW: [u8; 4] = [192, 0, 2, 1];
const SELF: [u8; 4] = [192, 0, 2, 7];
const MAC_A: [u8; 6] = [0x02, 0, 0, 0, 0, 0x0a];
const MAC_B: [u8; 6] = [0x02, 0, 0, 0, 0, 0x0b];
const REACHABLE: u16 = 0x02;
const STALE: u16 = 0x04;
const PROBE: u16 = 0x10;
const FAILED: u16 = 0x20;

/// An `ifinfomsg` message. `ty` 16 = new link, 17 = deleted link.
fn link_msg(ty: u16, family: u8, idx: i32, flags: u32, name: &str) -> Vec<u8> {
    let mut p = vec![family, 0, 1, 0];
    p.extend(idx.to_ne_bytes());
    p.extend(flags.to_ne_bytes());
    p.extend(0u32.to_ne_bytes());
    p.extend(nla(3, &[name.as_bytes(), &[0]].concat()));
    p.extend(nla(33, &[u8::from(flags & LOWER_UP != 0)]));
    nlmsg(ty, 0, 0, &p)
}

fn carrier(idx: i32, name: &str, on: bool) -> Vec<u8> {
    link_msg(16, 0, idx, UP | if on { LOWER_UP } else { 0 }, name)
}

/// An `ifaddrmsg` message. `ty` 20 = new address, 21 = deleted address.
fn addr_msg(ty: u16, idx: i32, scope: u8, ip: &[u8]) -> Vec<u8> {
    let family = if ip.len() == 4 { 2 } else { 10 };
    let mut p = vec![family, 24, 0, scope];
    p.extend((idx as u32).to_ne_bytes());
    p.extend(nla(1, ip));
    nlmsg(ty, 0, 0, &p)
}

/// An `rtmsg` message of a unicast route. `ty` 24 = new route, 25 = deleted route.
fn route_msg(ty: u16, dst_len: u8, table: u8, out_idx: i32, gw: &[u8], metric: u32) -> Vec<u8> {
    let mut p = vec![2, dst_len, 0, 0, table, 3, 0, 1];
    p.extend(0u32.to_ne_bytes());
    p.extend(nla(4, &(out_idx as u32).to_ne_bytes()));
    p.extend(nla(5, gw));
    p.extend(nla(6, &metric.to_ne_bytes()));
    nlmsg(ty, 0, 0, &p)
}

fn default_route(ty: u16, gw: [u8; 4]) -> Vec<u8> {
    route_msg(ty, 0, 254, ETH, &gw, 100)
}

/// A new `ndmsg` message.
fn neigh_msg(idx: i32, state: u16, ip: [u8; 4], mac: Option<[u8; 6]>) -> Vec<u8> {
    let mut p = vec![2, 0, 0, 0];
    p.extend(idx.to_ne_bytes());
    p.extend(state.to_ne_bytes());
    p.extend([0, 0]);
    p.extend(nla(1, &ip));
    if let Some(mac) = mac {
        p.extend(nla(2, &mac));
    }
    nlmsg(28, 0, 0, &p)
}

fn gateway(state: u16, mac: Option<[u8; 6]>) -> Vec<u8> {
    neigh_msg(ETH, state, GW, mac)
}

/// The scripted socket: what it receives and when, and the answers to the snapshot requests.
#[derive(Default)]
struct Fake {
    script: VecDeque<(u64, Received)>,
    snapshots: VecDeque<Vec<u8>>,
    now: u64,
}

impl Source for Fake {
    fn receive(&mut self) -> anyhow::Result<Received> {
        let (at, r) = self.script.pop_front().unwrap_or((self.now, Received::Idle));
        self.now = at;
        Ok(r)
    }
    fn snapshot(&mut self) -> anyhow::Result<Vec<Vec<u8>>> {
        Ok(self.snapshots.pop_front().into_iter().collect())
    }
    fn now_ns(&self) -> u64 {
        self.now
    }
}

/// eth0 up with an address and a default route.
fn start_state() -> Vec<u8> {
    [carrier(ETH, "eth0", true), carrier(OTHER, "docker0", true), addr_msg(20, ETH, 0, &SELF), default_route(24, GW)].concat()
}

fn listener(script: Vec<(u64, Received)>) -> Listener<Fake> {
    let fake = Fake { script: script.into(), snapshots: [start_state()].into(), now: 0 };
    Listener::new(fake, &["eth0".to_string()]).unwrap()
}

/// Each datagram at its own second; returns the events with the time of the read that gave them.
fn run(datagrams: Vec<Vec<u8>>) -> Vec<(u64, RtnlEvent)> {
    let script = datagrams.into_iter().enumerate().map(|(i, d)| ((i as u64 + 1) * SEC, Received::Datagram(d))).collect();
    drain(listener(script))
}

fn drain(mut l: Listener<Fake>) -> Vec<(u64, RtnlEvent)> {
    let mut out = Vec::new();
    while !l.source().script.is_empty() {
        let events = l.next_events().unwrap();
        let at = l.source().now;
        out.extend(events.into_iter().map(|e| (at, e)));
    }
    out
}

fn changes(events: &[(u64, RtnlEvent)]) -> Vec<RtnlChange> {
    events.iter().map(|(_, e)| e.change).collect()
}

#[test]
fn a_300_ms_carrier_loss_gives_down_and_up_300_ms_apart() {
    let script =
        vec![(SEC, Received::Datagram(carrier(ETH, "eth0", false))), (SEC + 300_000_000, Received::Datagram(carrier(ETH, "eth0", true)))];
    let got = drain(listener(script));
    assert_eq!(changes(&got), [LinkDown, LinkUp]);
    assert_eq!(got[1].0 - got[0].0, 300_000_000);
    assert!(got.iter().all(|(_, e)| e.iface.as_deref() == Some("eth0")), "{got:?}");
}

#[test]
fn only_changes_of_monitored_interfaces_are_recorded() {
    let got = run(vec![
        carrier(ETH, "eth0", true),
        addr_msg(20, ETH, 0, &SELF),
        default_route(24, GW),
        carrier(OTHER, "docker0", false),
        addr_msg(20, OTHER, 0, &[192, 0, 2, 9]),
        route_msg(24, 0, 254, OTHER, &GW, 100),
        neigh_msg(OTHER, FAILED, GW, None),
        // Of eth0, but not a default route, not the main table, not the gateway.
        route_msg(24, 24, 254, ETH, &GW, 100),
        route_msg(24, 0, 100, ETH, &GW, 100),
        neigh_msg(ETH, FAILED, [192, 0, 2, 50], None),
        // The IPv6 link-local address comes and goes with every link change.
        addr_msg(20, ETH, 253, &[0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]),
        // A bridge port message is not the removal of the interface.
        link_msg(17, 7, ETH, UP, "eth0"),
    ]);
    assert_eq!(got, [], "a repeat of the start state and foreign messages record nothing");
}

#[test]
fn addresses_routes_and_the_gateway_are_recorded_by_role() {
    let got = run(vec![
        gateway(REACHABLE, Some(MAC_A)),
        gateway(STALE, Some(MAC_A)),
        gateway(PROBE, Some(MAC_A)),
        gateway(FAILED, None),
        gateway(REACHABLE, Some(MAC_A)),
        gateway(REACHABLE, Some(MAC_B)),
        default_route(25, GW),
        default_route(24, [192, 0, 2, 2]),
        addr_msg(21, ETH, 0, &SELF),
        addr_msg(20, ETH, 0, &SELF),
    ]);
    let want = [
        GatewayReachable,
        GatewayFailed,
        GatewayReachable,
        GatewayReachable,
        DefaultRouteRemoved,
        DefaultRouteSet,
        SelfAddrRemoved,
        // The kernel drops the IPv4 routes with the last address and sends no message.
        DefaultRouteRemoved,
        SelfAddrAdded,
    ];
    assert_eq!(changes(&got), want);
    assert!(got.iter().all(|(_, e)| e.family == Some(IpFamily::V4)), "{got:?}");
    let hashes: Vec<_> = got[..4].iter().map(|(_, e)| e.gateway_mac_hash.clone().unwrap()).collect();
    assert!(hashes[0] == hashes[1] && hashes[0] == hashes[2] && hashes[0] != hashes[3], "{hashes:?}");
    // Every field of an event is in its debug text; MAC bytes would print as `2, 0, 0`.
    let stored = format!("{got:?}");
    for raw in ["192.0.2", "192, 0, 2", "02:00:00", "020000", "2, 0, 0"] {
        assert!(!stored.contains(raw), "{raw} in {stored}");
    }
}

/// Task 0648: a MAC that names no router has no hash, so two paths with it are not one router. The
/// last real one stays.
#[test]
fn a_mac_that_names_no_router_has_no_hash() {
    let hash = |macs: &[[u8; 6]]| {
        let got = run(macs.iter().map(|m| gateway(REACHABLE, Some(*m))).collect());
        got.into_iter().map(|(_, e)| e.gateway_mac_hash.is_some()).collect::<Vec<_>>()
    };
    const HIDDEN: [u8; 6] = [2, 0, 0, 0, 0, 0];
    for mac in [HIDDEN, [0; 6], [0xff; 6], [1, 0, 0x5e, 0, 0, 1]] {
        assert_eq!(hash(&[mac]), [false], "{mac:?}");
        assert_eq!(hash(&[mac, MAC_A]), [false, true], "the first real MAC gets its hash after {mac:?}");
        assert_eq!(hash(&[MAC_A, mac, MAC_A]), [true], "no change after {mac:?}");
    }
}

#[test]
fn a_new_kernel_interface_with_the_monitored_name_is_followed() {
    let got = run(vec![
        link_msg(17, 0, ETH, 0, "eth0"),
        carrier(7, "eth0", true),
        carrier(7, "eth0", false),
        // Renamed: the monitored name has no interface now.
        carrier(7, "enx0", false),
        carrier(7, "enx0", true),
    ]);
    assert_eq!(changes(&got), [LinkRemoved, LinkAdded, LinkUp, LinkDown, LinkRemoved]);
}

#[test]
fn admin_down_records_the_routes_that_the_kernel_drops() {
    let got = run(vec![link_msg(16, 0, ETH, 0, "eth0")]);
    assert_eq!(changes(&got), [LinkDown, DefaultRouteRemoved]);
}

/// The changes of one lost kernel message: `before` is the state at the start, `after` the state
/// that the new snapshot finds. The `gap` comes first.
fn lost(ifaces: &[&str], before: Vec<u8>, after: Vec<u8>) -> Vec<(RtnlChange, Option<String>)> {
    let fake = Fake { script: [(SEC, Received::Overrun), (2 * SEC, Received::Idle)].into(), snapshots: [before, after].into(), now: 0 };
    let ifaces: Vec<String> = ifaces.iter().map(ToString::to_string).collect();
    drain(Listener::new(fake, &ifaces).unwrap()).into_iter().map(|(_, e)| (e.change, e.iface)).collect()
}

#[test]
fn a_lost_kernel_message_gives_a_gap_and_the_differences_of_a_new_snapshot() {
    let on = |idx, name: &str| carrier(idx, name, true);
    let of = |change, name: &str| (change, Some(name.to_string()));
    let gap = (Gap, None);
    let two = [on(ETH, "eth0"), on(OTHER, "eth1")].concat();
    let got = lost(&["eth0", "eth1"], two.clone(), [on(ETH, "eth0"), carrier(OTHER, "eth1", false)].concat());
    assert_eq!(got, [gap.clone(), of(LinkDown, "eth1")], "one of two links went down and stays down");
    assert_eq!(lost(&["eth0", "eth1"], two.clone(), two), std::slice::from_ref(&gap), "down and up again inside the gap: no record");

    let gone = lost(&["eth0"], start_state(), Vec::new());
    assert_eq!(gone, [gap.clone(), of(LinkRemoved, "eth0")], "the interface is gone");
    let back = lost(&["eth0"], Vec::new(), on(ETH, "eth0"));
    assert_eq!(back, [gap.clone(), of(LinkAdded, "eth0"), of(LinkUp, "eth0")], "the interface is new");

    // Another address with the same route: the route is not reported as lost.
    let moved = [on(ETH, "eth0"), addr_msg(20, ETH, 0, &[192, 0, 2, 8]), default_route(24, GW)].concat();
    let got = lost(&["eth0"], start_state(), moved);
    assert_eq!(got, [gap.clone(), of(SelfAddrAdded, "eth0"), of(SelfAddrRemoved, "eth0")]);
    let no_route = [on(ETH, "eth0"), addr_msg(20, ETH, 0, &SELF)].concat();
    assert_eq!(lost(&["eth0"], start_state(), no_route), [gap.clone(), of(DefaultRouteRemoved, "eth0")]);

    let up = [start_state(), gateway(REACHABLE, Some(MAC_A))].concat();
    let failed = [start_state(), gateway(FAILED, None)].concat();
    assert_eq!(lost(&["eth0"], up.clone(), failed), [gap.clone(), of(GatewayFailed, "eth0")]);
    // The gateway stays reachable with the same MAC: the snapshot hashes it with the same salt, so
    // the hash is equal and no `gateway_reachable` is written after a gap.
    assert_eq!(lost(&["eth0"], up.clone(), up.clone()), std::slice::from_ref(&gap));
    // The kernel expired the neighbour entry: the gateway state is unknown, not changed.
    assert_eq!(lost(&["eth0"], up, start_state()), [gap]);
}

#[test]
fn a_link_that_went_down_in_lost_messages_can_come_up_again() {
    let script = vec![(SEC, Received::Overrun), (2 * SEC, Received::Idle), (3 * SEC, Received::Datagram(carrier(ETH, "eth0", true)))];
    let mut l = listener(script);
    l.source().snapshots.push_back([carrier(ETH, "eth0", false), addr_msg(20, ETH, 0, &SELF), default_route(24, GW)].concat());
    let got = drain(l);
    assert_eq!(changes(&got), [Gap, LinkDown, LinkUp]);
    assert_eq!(got[0].1.lost, None, "the count of lost kernel messages is unknown");
}

#[test]
fn a_burst_of_gateway_changes_is_bounded_and_counted() {
    let flips: Vec<u8> = (0..1000).flat_map(|i| gateway(if i % 2 == 0 { FAILED } else { REACHABLE }, None)).collect();
    let foreign: Vec<u8> = (0..1000u32).flat_map(|i| neigh_msg(ETH, FAILED, [198, 51, 100, (i % 250) as u8], None)).collect();
    let mut l = listener(vec![(SEC, Received::Datagram(foreign)), (SEC, Received::Datagram(flips))]);
    assert_eq!(l.next_events().unwrap(), [], "other neighbours");
    let stored = l.next_events().unwrap().len();
    assert_eq!(stored, limits::BURST as usize);
    let mark = l.flush().expect("the dropped events are marked");
    assert_eq!((mark.change, mark.lost), (Gap, Some(1000 - stored as u64)));
    assert_eq!(l.flush(), None);
}

#[test]
fn the_bound_opens_again_and_reports_the_loss_after_a_minute() {
    let flips: Vec<u8> = (0..100).flat_map(|i| gateway(if i % 2 == 0 { FAILED } else { REACHABLE }, None)).collect();
    let later = limits::GAP_REPORT_NS + 2 * SEC;
    let got = drain(listener(vec![
        (SEC, Received::Datagram(flips)),
        (later, Received::Idle),
        (later, Received::Datagram(carrier(ETH, "eth0", false))),
    ]));
    let tail: Vec<_> = got[limits::BURST as usize..].iter().map(|(_, e)| (e.change, e.lost)).collect();
    assert_eq!(tail, [(Gap, Some(100 - u64::from(limits::BURST))), (LinkDown, None)]);
}

/// The real socket on the test host's kernel (no permission needed): the group numbers and the
/// dump requests are right when the kernel answers them. Every Linux host has a loopback link.
#[test]
fn the_kernel_answers_the_subscription_and_the_snapshot() {
    let mut socket = Socket::open().unwrap();
    let datagrams = socket.snapshot().unwrap();
    let facts = facts(&datagrams).unwrap();
    assert!(facts.iter().any(|f| matches!(f, parse::Kernel::Link { name: Some(n), .. } if n == "lo")), "{facts:?}");
}
