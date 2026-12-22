//! Which entry of the error queue is the send stamp, and which options the sockets have.

use super::*;
use nix::sys::socket::{Timestamps, getsockopt};
use nix::sys::time::TimeSpec;

const ORIGIN_ICMP: u8 = 2;
const ORIGIN_ICMP6: u8 = 3;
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
        assert_eq!(send_stamp(cmsgs.into_iter()), want, "{case}");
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
