//! Which entry of the error queue is the send stamp, and which options the sockets have.

use super::*;
use nix::sys::socket::{Timestamps, getsockopt};
use nix::sys::time::TimeSpec;

/// `SCM_TSTAMP_SND` and `SCM_TSTAMP_ACK`.
const TSTAMP_SND: u32 = 0;
const TSTAMP_ACK: u32 = 2;

fn stamp(secs: i64) -> ControlMessageOwned {
    let zero = TimeSpec::new(0, 0);
    ControlMessageOwned::ScmTimestampsns(Timestamps { system: TimeSpec::new(secs, 5), hw_trans: zero, hw_raw: zero })
}

fn no_stamp() -> ControlMessageOwned {
    let zero = TimeSpec::new(0, 0);
    ControlMessageOwned::ScmTimestampsns(Timestamps { system: zero, hw_trans: zero, hw_raw: zero })
}

fn entry(ee_origin: u8, ee_info: u32, ee_data: u32) -> libc::sock_extended_err {
    libc::sock_extended_err { ee_errno: 0, ee_origin, ee_type: 0, ee_code: 0, ee_pad: 0, ee_info, ee_data }
}

fn v4(origin: u8, info: u32, data: u32) -> ControlMessageOwned {
    ControlMessageOwned::Ipv4RecvErr(entry(origin, info, data), None)
}

fn v6(origin: u8, info: u32, data: u32) -> ControlMessageOwned {
    ControlMessageOwned::Ipv6RecvErr(entry(origin, info, data), None)
}

#[test]
fn only_the_queue_stamp_of_the_first_packet_is_the_send_stamp() {
    let at = UNIX_EPOCH.checked_add(Duration::new(100, 5));
    let rows = [
        ("IPv4", vec![stamp(100), v4(ORIGIN_TIMESTAMPING, TSTAMP_SCHED, 0)], at),
        ("IPv6", vec![stamp(100), v6(ORIGIN_TIMESTAMPING, TSTAMP_SCHED, 0)], at),
        ("the other order", vec![v4(ORIGIN_TIMESTAMPING, TSTAMP_SCHED, 0), stamp(100)], at),
        ("an ICMP error with a stamp of its arrival", vec![stamp(100), v4(ORIGIN_ICMP, TSTAMP_SCHED, 0)], None),
        ("an ICMPv6 error", vec![stamp(100), v6(ORIGIN_ICMP6, TSTAMP_SCHED, 0)], None),
        ("the stamp of the driver", vec![stamp(100), v4(ORIGIN_TIMESTAMPING, TSTAMP_SND, 0)], None),
        ("the stamp of an answer", vec![stamp(100), v4(ORIGIN_TIMESTAMPING, TSTAMP_ACK, 0)], None),
        ("the stamp of a later packet", vec![stamp(100), v4(ORIGIN_TIMESTAMPING, TSTAMP_SCHED, 1)], None),
        ("the kernel wrote 0", vec![no_stamp(), v4(ORIGIN_TIMESTAMPING, TSTAMP_SCHED, 0)], None),
        ("no stamp in the entry", vec![v4(ORIGIN_TIMESTAMPING, TSTAMP_SCHED, 0)], None),
        ("a stamp without its entry", vec![stamp(100)], None),
        ("nothing", vec![], None),
    ];
    for (case, cmsgs, want) in rows {
        let want = want.map(Entry::Sent);
        let sent = Some(entry_of(cmsgs.into_iter())).filter(|e| matches!(e, Entry::Sent(_)));
        assert_eq!(sent, want, "{case}");
    }
}

/// `SO_TIMESTAMP` or `SO_TIMESTAMPNS` would make a stamp in the read call when the kernel has none:
/// "0 ms" on a slow host.
#[test]
fn no_socket_asks_for_a_stamp_of_the_read_call() {
    let echo = Socket::new(Domain::IPV4, Type::DGRAM, None).unwrap();
    assert!(Stamps::ask(&echo).on);
    let KeepOn { _sock: keep } = KeepOn::open().unwrap();
    for (name, sock, want) in [("echo", &echo, echo_flags()), ("keep on", &keep, receive_flags())] {
        assert_eq!(getsockopt(sock, sockopt::Timestamping).unwrap(), want, "{name}");
        assert!(!getsockopt(sock, sockopt::ReceiveTimestamp).unwrap(), "{name}");
        assert!(!getsockopt(sock, sockopt::ReceiveTimestampns).unwrap(), "{name}");
    }
    assert!(keep.local_addr().unwrap().as_socket().is_none_or(|a| a.port() == 0), "no port: no packet can come");
}

/// Task 0668, H1: the origin says what an entry is. An error that this host made itself (origin 1) is no refusal.
#[test]
fn an_icmp_error_has_its_type_its_code_and_its_sender() {
    let ee = |ee_origin, ee_errno: i32, ee_type, ee_code| libc::sock_extended_err {
        ee_errno: ee_errno as u32,
        ee_origin,
        ee_type,
        ee_code,
        ee_pad: 0,
        ee_info: 0,
        ee_data: 0,
    };
    let from4 = libc::sockaddr_in {
        sin_family: libc::AF_INET as libc::sa_family_t,
        sin_port: 0,
        sin_addr: libc::in_addr { s_addr: u32::from_ne_bytes([192, 0, 2, 1]) },
        sin_zero: [0; 8],
    };
    let ip6: std::net::Ipv6Addr = "fe80::1".parse().unwrap();
    let from6 = libc::sockaddr_in6 {
        sin6_family: libc::AF_INET6 as libc::sa_family_t,
        sin6_port: 0,
        sin6_flowinfo: 0,
        sin6_addr: libc::in6_addr { s6_addr: ip6.octets() },
        sin6_scope_id: 2,
    };
    let (host, port) = (libc::EHOSTUNREACH, libc::ECONNREFUSED);
    let v4 = |origin| entry_of([stamp(100), ControlMessageOwned::Ipv4RecvErr(ee(origin, host, 3, 1), Some(from4))].into_iter());
    let want = IcmpError { v6: false, icmp_type: 3, code: 1, errno: host, from: Some(IpAddr::from([192, 0, 2, 1])) };
    assert_eq!(v4(ORIGIN_ICMP), Entry::Icmp(want));
    assert_eq!(v4(1), Entry::Else, "made by this host without a message");
    let v6 = entry_of([ControlMessageOwned::Ipv6RecvErr(ee(ORIGIN_ICMP6, port, 1, 4), Some(from6))].into_iter());
    assert_eq!(v6, Entry::Icmp(IcmpError { v6: true, icmp_type: 1, code: 4, errno: port, from: Some(ip6.into()) }));
}

/// Task 0668, I2: only an echo of the tick asks for the ICMP errors. The LAN sweep, `check`, the calibration and the hop
/// search use [`Stamps::ask`].
#[test]
fn only_an_echo_of_the_tick_asks_for_the_icmp_errors() {
    let four = |ask: fn(&Socket)| {
        let sock = Socket::new(Domain::IPV4, Type::DGRAM, None).unwrap();
        ask(&sock);
        getsockopt(&sock, sockopt::Ipv4RecvErr).unwrap()
    };
    let six = |ask: fn(&Socket)| {
        let sock = Socket::new(Domain::IPV6, Type::DGRAM, None).unwrap();
        ask(&sock);
        getsockopt(&sock, sockopt::Ipv6RecvErr).unwrap()
    };
    let plain = |s: &Socket| {
        let stamps = Stamps::ask(s);
        assert!(!stamps.errors && !stamps.ttl);
    };
    let tick = |s: &Socket| assert_eq!(Stamps::ask_all(s).1, Asked { errors: Ok(()), ttl: Ok(()) });
    assert_eq!((four(plain), six(plain), four(tick), six(tick)), (false, false, true, true));
}
