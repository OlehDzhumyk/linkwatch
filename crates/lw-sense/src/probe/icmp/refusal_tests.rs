//! The refusals of an echo on a scripted socket: the CI container refuses ping sockets, and no test can make a router
//! refuse. The real error queue is in `echo_stamp_tests.rs`.

use super::*;
use crate::probe::v6::{Stage, code_at};
use nix::libc::{EACCES, ECONNREFUSED, EHOSTDOWN, EHOSTUNREACH, EMSGSIZE, ENETUNREACH, ENONET, ENOPROTOOPT, EOPNOTSUPP, EPROTO, EREMOTEIO};
use std::collections::VecDeque;
use std::net::Ipv4Addr;
use std::time::{Duration, UNIX_EPOCH};

const ROUTER: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
const FAR: IpAddr = IpAddr::V4(Ipv4Addr::new(8, 8, 4, 4));

fn icmp(v6: bool, icmp_type: u8, code: u8, errno: i32) -> IcmpError {
    IcmpError { v6, icmp_type, code, errno, from: Some(ROUTER) }
}

fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

/// One step of the kernel: what is in the error queue, and then the answer to one `recv`.
#[derive(Default)]
struct Script {
    queue: VecDeque<Entry>,
    recv: VecDeque<Answer>,
}

enum Answer {
    Packet(usize),
    /// The pending error of the socket, and what comes into the error queue with it.
    Error(i32, Vec<Entry>),
}

impl Queues for Script {
    fn entry(&mut self) -> Option<Entry> {
        self.queue.pop_front()
    }
    fn packet(&mut self, _: &mut [u8]) -> io::Result<Packet> {
        match self.recv.pop_front() {
            None => Err(io::ErrorKind::WouldBlock.into()),
            Some(Answer::Packet(len)) => Ok(Packet { len, stamp: None, ttl: None }),
            Some(Answer::Error(errno, entries)) => {
                self.queue.extend(entries);
                Err(io::Error::from_raw_os_error(errno))
            }
        }
    }
}

/// The packet, or the error code of the probe; `None`: it waits on, so it ends as `timeout`.
fn next(seen: &mut Seen, script: &mut Script) -> Option<Result<usize, &'static str>> {
    match seen.next(script, &mut []) {
        Ok(p) => Some(Ok(p.len)),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => None,
        Err(e) => Some(Err(code_at(Stage::Recv, &e))),
    }
}

/// Each ICMP type and code: (type, code, error number, the error code that a probe had before `IP_RECVERR`). The two
/// numbers are those of `icmp_err_convert`, `ping_err` and `icmpv6_err_convert` of the kernel.
type Row = (u8, u8, i32, Option<&'static str>);

const V4: [Row; 22] = [
    (3, 0, ENETUNREACH, None),
    (3, 1, EHOSTUNREACH, None),
    (3, 2, ENOPROTOOPT, Some("recv_failed")),
    (3, 3, ECONNREFUSED, Some("refused")),
    (3, 4, EMSGSIZE, Some("recv_failed")),
    (3, 5, EOPNOTSUPP, None),
    (3, 6, ENETUNREACH, Some("unreachable")),
    (3, 7, EHOSTDOWN, Some("unreachable")),
    (3, 8, ENONET, Some("recv_failed")),
    (3, 9, ENETUNREACH, Some("unreachable")),
    (3, 10, EHOSTUNREACH, Some("unreachable")),
    (3, 11, ENETUNREACH, None),
    (3, 12, EHOSTUNREACH, None),
    (3, 13, EHOSTUNREACH, Some("unreachable")),
    (3, 14, EHOSTUNREACH, Some("unreachable")),
    (3, 15, EHOSTUNREACH, Some("unreachable")),
    (4, 0, EREMOTEIO, None),
    (5, 1, EREMOTEIO, None),
    (11, 0, EHOSTUNREACH, None),
    (11, 1, EHOSTUNREACH, None),
    (12, 0, EPROTO, Some("recv_failed")),
    (12, 1, EPROTO, Some("recv_failed")),
];

const V6: [Row; 13] = [
    (1, 0, ENETUNREACH, None),
    (1, 1, EACCES, Some("prohibited")),
    (1, 2, EHOSTUNREACH, None),
    (1, 3, EHOSTUNREACH, None),
    (1, 4, ECONNREFUSED, Some("refused")),
    (1, 5, EACCES, Some("prohibited")),
    (1, 6, EACCES, Some("prohibited")),
    (1, 7, EPROTO, Some("recv_failed")),
    (2, 0, EMSGSIZE, None),
    (3, 0, EHOSTUNREACH, None),
    (3, 1, EHOSTUNREACH, None),
    (4, 1, EPROTO, Some("recv_failed")),
    (100, 0, EPROTO, None),
];

/// Task 0668, I1: "host unreachable" from a hop is an error of `recv` now, and the probe still waits for its limit. The
/// kernel sets the error of the socket before or after this program reads the queue: both orders have one result.
#[test]
fn each_type_and_code_gives_the_result_that_it_gave_without_the_option() {
    for (v6, rows) in [(false, V4.as_slice()), (true, V6.as_slice())] {
        for &(icmp_type, code, errno, want) in rows {
            let case = format!("v6 {v6}: type {icmp_type} code {code}");
            let e = icmp(v6, icmp_type, code, errno);
            let queue_first = Script { queue: [Entry::Icmp(e)].into(), recv: [Answer::Error(errno, vec![])].into() };
            let error_first = Script { queue: VecDeque::new(), recv: [Answer::Error(errno, vec![Entry::Icmp(e)])].into() };
            for mut script in [queue_first, error_first] {
                let mut seen = Seen::default();
                assert_eq!(next(&mut seen, &mut script), want.map(Err), "{case}");
                let is_refusal = !matches!((v6, icmp_type), (false, 4 | 5) | (true, 100));
                assert_eq!(seen.refusal, is_refusal.then_some(e), "{case}");
                if want.is_none() {
                    // The answer after the refusal is still the answer, and the refusal stays.
                    script.recv.push_back(Answer::Packet(64));
                    assert_eq!(next(&mut seen, &mut script), Some(Ok(64)), "{case}");
                    assert_eq!(seen.refusal.is_some(), is_refusal, "{case}");
                }
            }
        }
    }
}

/// H1: one error queue has the send stamp and the refusal. Neither takes the place of the other.
#[test]
fn the_send_stamp_and_the_refusal_are_both_found_in_both_orders() {
    let (stamp, waits, ends) = (Entry::Sent(at(7)), icmp(false, 3, 1, EHOSTUNREACH), icmp(false, 3, 3, ECONNREFUSED));
    for e in [waits, ends] {
        for queue in [vec![stamp, Entry::Icmp(e)], vec![Entry::Icmp(e), stamp], vec![Entry::Else, Entry::Icmp(e), Entry::Else, stamp]] {
            let (case, mut seen) = (format!("{queue:?}"), Seen::default());
            seen.rest(&mut Script { queue: queue.into(), ..Default::default() });
            assert_eq!((seen.sent, seen.refusal), (Some(at(7)), Some(e)), "{case}");
        }
    }
}

/// H2: two hops refuse one echo. The first is kept, but the one that ends the probe is its cause.
#[test]
fn of_two_refusals_the_first_is_kept_or_the_one_that_ends_the_probe() {
    let (first, second) = (icmp(false, 3, 1, EHOSTUNREACH), IcmpError { from: Some(FAR), ..icmp(false, 3, 0, ENETUNREACH) });
    let hard = IcmpError { from: Some(FAR), ..icmp(false, 3, 13, EHOSTUNREACH) };
    let run = |a: IcmpError, b: IcmpError| {
        let mut seen = Seen::default();
        let recv = [Answer::Error(a.errno, vec![]), Answer::Error(b.errno, vec![Entry::Icmp(b)])].into();
        let got = next(&mut seen, &mut Script { queue: [Entry::Icmp(a)].into(), recv });
        (got, seen.refusal)
    };
    assert_eq!(run(first, second), (None, Some(first)));
    // The same error number as the one that was passed over.
    assert_eq!(run(first, hard), (Some(Err("unreachable")), Some(hard)));
}

/// An error that no entry of the queue explains stays the error of the probe, as before.
#[test]
fn an_error_without_an_entry_ends_the_probe() {
    let mut script = Script { recv: [Answer::Error(nix::libc::ENETDOWN, vec![])].into(), ..Default::default() };
    assert_eq!(next(&mut Seen::default(), &mut script), Some(Err("net_down")));
}

/// A flood of errors does not hold the task: each call reads a bounded part.
#[test]
fn a_flood_of_errors_does_not_hold_the_task() {
    struct Flood(usize);
    impl Queues for Flood {
        fn entry(&mut self) -> Option<Entry> {
            self.0 += 1;
            Some(Entry::Icmp(icmp(false, 3, 1, EHOSTUNREACH)))
        }
        fn packet(&mut self, _: &mut [u8]) -> io::Result<Packet> {
            self.0 += 1;
            Err(io::Error::from_raw_os_error(EHOSTUNREACH))
        }
    }
    let (mut seen, mut flood) = (Seen::default(), Flood(0));
    assert_eq!(seen.next(&mut flood, &mut []).unwrap_err().kind(), io::ErrorKind::WouldBlock);
    seen.rest(&mut flood);
    assert!(flood.0 <= 1000, "{} reads", flood.0);
}

/// H2, I4: the sender becomes a role. "Own" is this host: no answer to its ARP request, and the address of the socket.
#[test]
fn a_sender_has_a_role() {
    let ip = |s: &str| Some(s.parse::<IpAddr>().unwrap());
    let own = [ip("192.0.2.10"), ip("2001:db8::10")];
    let hops = [
        Hops { gateway: Some(ROUTER), isp_hop: ip("100.64.0.1") },
        Hops { gateway: ip("fe80::1"), isp_hop: None },
        // The router is the hop too: the nearer role.
        Hops { gateway: Some(ROUTER), isp_hop: Some(ROUTER) },
    ];
    let rows = [
        (ip("192.0.2.10"), 0, 0, RefusedBy::Own),
        (ip("2001:db8::10"), 1, 1, RefusedBy::Own),
        (ip("127.0.0.1"), 0, 0, RefusedBy::Own),
        (ip("::1"), 1, 1, RefusedBy::Own),
        (Some(ROUTER), 0, 0, RefusedBy::Gateway),
        (Some(ROUTER), 0, 2, RefusedBy::Gateway),
        (ip("fe80::1"), 1, 1, RefusedBy::Gateway),
        (ip("100.64.0.1"), 0, 0, RefusedBy::IspHop),
        (ip("100.64.0.2"), 0, 0, RefusedBy::Private),
        (ip("10.0.0.1"), 0, 0, RefusedBy::Private),
        (ip("fd00::1"), 1, 1, RefusedBy::Private),
        (ip("fe80::2"), 1, 1, RefusedBy::Private),
        (Some(FAR), 0, 0, RefusedBy::Public),
        (ip("2606:4700::1"), 1, 1, RefusedBy::Public),
        (ip("0.0.0.0"), 0, 0, RefusedBy::Other),
        (ip("::"), 1, 1, RefusedBy::Other),
        (None, 0, 0, RefusedBy::Other),
    ];
    for (from, family, path, want) in rows {
        assert_eq!(role(from, own[family], &hops[path]), want, "{from:?} on path {path}");
    }
}
