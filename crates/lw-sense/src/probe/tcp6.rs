//! TCP connect over IPv6, bound to one interface (task 0228, ADR 0012 `tcp6`).
//!
//! The non-blocking connect is done by hand (review 0228 r2 f1), so the error code says where the
//! error came: `connect(2)` that fails at once never sent a SYN (a local `prohibit` or `blackhole`
//! route, an LSM or BPF denial: EACCES, EPERM, EINVAL; a local `unreachable` route: ENETUNREACH), so it is local ([`Stage::Open`]); only an
//! error after EINPROGRESS came after the SYN left the host ([`Stage::TcpConnect`]). A completed
//! handshake and a refusal (RST) both prove that the host answered: both are `ok`, as in
//! [`super::tcp`].

use super::bind::bind_socket;
use super::tcp::connected;
use super::v6::{Stage, code_at, is_local_error};
use super::{err_code, errno, ms, tcp_info};
use crate::model::ProbeResult;
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::io;
use std::net::SocketAddrV6;
use std::time::Duration;
use tokio::time::{Instant, timeout};

/// What the first `connect(2)` call of a non-blocking socket gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Begun {
    /// Connected at once (a loopback peer can do that).
    Connected,
    /// Refused at once: the peer answered with RST.
    Refused,
    /// EINPROGRESS: the SYN is on its way; the answer comes later.
    Pending,
    /// The call failed: nothing left the host. The error code.
    Failed(&'static str),
}

/// The meaning of the result `r` of the first `connect(2)` call.
pub(crate) fn begun(r: &io::Result<()>) -> Begun {
    match r {
        Ok(()) => Begun::Connected,
        Err(e) if e.raw_os_error().is_some_and(errno::is_connect_pending) => Begun::Pending,
        Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => Begun::Refused,
        Err(e) => Begun::Failed(local_code(code_at(Stage::Open, e))),
    }
}

/// The code of a first `connect(2)` call that failed: always local, since no SYN left the host
/// (ADR 0012 addendum item 1). A code that names a network answer elsewhere (`unreachable` of
/// ENETUNREACH or EHOSTUNREACH: a local `unreachable` route, or no default route) becomes
/// `connect_failed` (review 0462 r1 f4).
fn local_code(code: &'static str) -> &'static str {
    if is_local_error(code) { code } else { "connect_failed" }
}

/// Connects to `dst` through `iface` within `timeout_d`; RTT is the handshake time.
pub async fn connect(iface: &str, dst: SocketAddrV6, timeout_d: Duration) -> ProbeResult {
    let sock = match open(iface) {
        Ok(s) => s,
        Err(code) => return ProbeResult::fail(code),
    };
    let scope = if super::icmp6::is_link_local(*dst.ip()) { crate::link::ifindex_sysfs(iface).known().unwrap_or(0) } else { 0 };
    let start = Instant::now();
    match begun(&sock.connect(&SockAddr::from(SocketAddrV6::new(*dst.ip(), dst.port(), 0, scope)))) {
        Begun::Connected => return connected(start.elapsed(), tcp_info::handshake(&sock)),
        Begun::Refused => return ProbeResult::ok(ms(start.elapsed())),
        Begun::Failed(code) => return ProbeResult::fail(code),
        Begun::Pending => {}
    }
    let std_stream: std::net::TcpStream = sock.into();
    let stream = match tokio::net::TcpStream::from_std(std_stream) {
        Ok(s) => s,
        Err(e) => return ProbeResult::fail(err_code(&e, "socket_failed")),
    };
    let after = match timeout(timeout_d, stream.writable()).await {
        Err(_) => return ProbeResult::fail("timeout"),
        Ok(Err(e)) => Some(e),
        Ok(Ok(())) => stream.take_error().unwrap_or_else(Some),
    };
    match after {
        None => connected(start.elapsed(), tcp_info::handshake(&stream)),
        Some(e) if e.kind() == io::ErrorKind::ConnectionRefused => ProbeResult::ok(ms(start.elapsed())),
        Some(e) => ProbeResult::fail(code_at(Stage::TcpConnect, &e)),
    }
}

/// A non-blocking IPv6 TCP socket bound to `iface`.
fn open(iface: &str) -> Result<Socket, &'static str> {
    let s = Socket::new(Domain::IPV6, Type::STREAM, Some(Protocol::TCP)).map_err(|e| code_at(Stage::Open, &e))?;
    s.set_nonblocking(true).map_err(|e| err_code(&e, "socket_failed"))?;
    bind_socket(&s, iface)?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::v6::counts_as_loss;

    /// Review 0228 r2 f1 (task 0462 reject 5): an error of the first `connect(2)` call is local
    /// (no SYN left the host: a `prohibit` or `blackhole` route, an LSM or BPF denial); the same
    /// errno after EINPROGRESS is an answer of the network, so it is loss. Review 0462 r1 f4: also
    /// ENETUNREACH and EHOSTUNREACH at once (a local `unreachable` route, no default route).
    /// POSIX numbers, so Unix.
    #[cfg(unix)]
    #[test]
    fn an_immediate_connect_error_is_local_and_a_later_one_is_loss() {
        use libc::*;
        let mut wrong = Vec::new();
        for errno in [EACCES, EPERM, EINVAL, EADDRNOTAVAIL, ENETDOWN, ENETUNREACH, EHOSTUNREACH] {
            let r: io::Result<()> = Err(io::Error::from_raw_os_error(errno));
            match begun(&r) {
                Begun::Failed(code) if !counts_as_loss(&ProbeResult::fail(code)) => {}
                other => wrong.push(format!("immediate errno {errno}: {other:?} counts as network loss")),
            }
        }
        for errno in [EACCES, EPERM, ECONNRESET, ETIMEDOUT] {
            let code = code_at(Stage::TcpConnect, &io::Error::from_raw_os_error(errno));
            if !counts_as_loss(&ProbeResult::fail(code)) {
                wrong.push(format!("errno {errno} after the SYN: {code} is not loss"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert_eq!(begun(&Err(io::Error::from_raw_os_error(EINPROGRESS))), Begun::Pending);
        assert_eq!(begun(&Err(io::Error::from_raw_os_error(ECONNREFUSED))), Begun::Refused, "an RST is an answer");
        assert_eq!(begun(&Ok(())), Begun::Connected);
    }

    #[tokio::test]
    async fn missing_device_is_a_local_error() {
        let r = connect("nosuchif0", "[2001:db8::1]:443".parse().unwrap(), Duration::from_millis(200)).await;
        let code = r.err.as_deref().unwrap_or_default();
        assert!(!r.ok && !counts_as_loss(&r), "got {code}");
    }
}
