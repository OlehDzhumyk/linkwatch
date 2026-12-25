//! The host part from the times of one echo: the state table of task 0641, without a socket. The
//! real sockets are in `echo_stamp_tests.rs`.

use super::*;
use std::time::UNIX_EPOCH;

#[cfg(target_os = "linux")]
#[path = "echo_stamp_tests.rs"]
mod real_sockets;

/// Task 0668, review 2 f3 and f4: only a refused socket says that this host does not give the detail. No device, no route
/// and a refused target do not.
#[test]
fn only_a_refused_socket_says_that_the_options_are_refused() {
    let no = Err(std::io::ErrorKind::PermissionDenied);
    let mut rows = vec![(NotSent::Socket("permission"), Some(Asked { errors: no, ttl: no })), (NotSent::Target("permission"), None)];
    for code in ["no_device", "unreachable", "net_down", "no_addr", "bind_failed", "socket_failed", crate::probe::FD_LIMIT] {
        rows.extend([(NotSent::Socket(code), None), (NotSent::Target(code), None)]);
    }
    for (why, asked) in rows {
        let e = Echoed::not_sent(why);
        assert_eq!((e.asked, e.result), (asked, ProbeResult::fail(why.code())), "{why:?}");
    }
}

/// Review 2 f4: the kernel refuses a target of an open socket (a broadcast address) with the error of a refused socket.
/// macOS takes this address.
#[cfg(target_os = "linux")]
#[test]
fn a_refused_target_is_not_a_refused_socket() {
    let sock = Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, None).unwrap();
    let broadcast = std::net::SocketAddr::from(([255, 255, 255, 255], 9));
    assert_eq!(connect(sock, &broadcast.into()).unwrap_err(), NotSent::Target("permission"));
}

/// A wall clock time: `ms` after the start of the echo.
fn wall(ms: f64) -> SystemTime {
    let start = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let away = Duration::from_secs_f64(ms.abs() / 1000.0);
    if ms < 0.0 { start - away } else { start + away }
}

/// An echo of 60 ms: queued after 2 ms, the send call took 2.5 ms, the reply came at 20 ms and we
/// read it at 60 ms.
fn slow_read() -> Readings {
    Readings {
        rtt: Duration::from_millis(60),
        start: wall(0.0),
        sent: wall(2.5),
        read: wall(60.0),
        send_stamp: Some(wall(2.0)),
        reply_stamp: Some(wall(20.0)),
    }
}

#[test]
fn the_host_part_is_measured_or_absent_never_zero_for_unknown() {
    let r = slow_read();
    let rows = [
        ("1: both parts, 2 ms and 40 ms", r, Some(42.0)),
        ("1: steps of 0.01 ms", Readings { send_stamp: Some(wall(0.126)), ..r }, Some(40.13)),
        ("1: a fast host is a measured 0", Readings { send_stamp: Some(r.start), reply_stamp: Some(r.read), ..r }, Some(0.0)),
        ("2: no send stamp", Readings { send_stamp: None, ..r }, None),
        ("3: no reply stamp", Readings { reply_stamp: None, ..r }, None),
        ("4: no stamp", Readings { send_stamp: None, reply_stamp: None, ..r }, None),
        ("5: the clock steps back before the read", Readings { read: wall(10.0), ..r }, None),
        ("5: the clock steps back before the send stamp", Readings { send_stamp: Some(wall(-1.0)), ..r }, None),
        ("5: the clock steps back before the start", Readings { read: wall(-100.0), ..r }, None),
        ("6: the clock steps an hour forward", Readings { read: wall(3_600_060.0), ..r }, None),
        ("7: a step of 5 ms, the sum is below the RTT", Readings { read: wall(65.0), ..r }, None),
        ("7: a step of 5 ms back, the sum is above 0", Readings { read: wall(55.0), ..r }, None),
        ("7: NTP turns the clock without a step", Readings { read: wall(60.02), ..r }, Some(42.02)),
        ("9: the packet waited for the router's address", Readings { send_stamp: Some(wall(10.0)), ..r }, None),
        ("the parts overlap, the sum is above the RTT", Readings { reply_stamp: Some(wall(1.0)), ..r }, None),
    ];
    for (case, readings, want) in rows {
        assert_eq!(readings.host_ms(), want, "{case}");
    }
}
