//! Unprivileged ICMPv6 echo over `SOCK_DGRAM`/`IPPROTO_ICMPV6` (task 0228, ADR 0012).
//!
//! The same ping socket rule as [`super::icmp`]: `net.ipv4.ping_group_range` also covers IPv6 ping
//! sockets; without it the socket call fails with EACCES (`"permission"`, a local error). The
//! kernel sets the identifier and the checksum, and gives replies without the IPv6 header. We
//! still check type, sequence and a random payload token.
//!
//! The source address is chosen by the kernel for each probe (no bind to an address), so a
//! privacy address that changes during the session does not break the probe. A link-local
//! destination (`fe80::/10`, the usual IPv6 gateway) gets the index of `iface` as its scope.

use super::v6::{Stage, code_at};
use super::{err_code, ms, random_bytes};
use crate::model::ProbeResult;
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::time::Duration;
use tokio::time::{Instant, timeout_at};

const ICMP6_ECHO_REQUEST: u8 = 128;
const ICMP6_ECHO_REPLY: u8 = 129;
const TOKEN_LEN: usize = 16;
const HDR_LEN: usize = 8;

/// Sends one ICMPv6 echo to `dst` through `iface` and waits up to `timeout`.
pub async fn ping(iface: &str, dst: Ipv6Addr, timeout: Duration) -> ProbeResult {
    let deadline = Instant::now() + timeout;
    let sock = match open(iface) {
        Ok(s) => s,
        Err(code) => return ProbeResult::fail(code),
    };
    let scope = if is_link_local(dst) { crate::link::ifindex_sysfs(iface).unwrap_or(0) } else { 0 };
    // Connecting gives hard ICMPv6 errors (unreachable) as a recv error instead of a timeout.
    if let Err(e) = sock.connect(&SockAddr::from(SocketAddrV6::new(dst, 0, 0, scope))) {
        return ProbeResult::fail(err_code(&e, "connect_failed"));
    }
    let std_sock: std::net::UdpSocket = sock.into();
    let sock = match tokio::net::UdpSocket::from_std(std_sock) {
        Ok(s) => s,
        Err(e) => return ProbeResult::fail(err_code(&e, "socket_failed")),
    };
    let token = random_bytes();
    let seq = u16::from_be_bytes([token[0], token[1]]);
    let pkt = echo_request(seq, &token);
    let start = Instant::now();
    match timeout_at(deadline, sock.send(&pkt)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => return ProbeResult::fail(code_at(Stage::Send, &e)),
        Err(_) => return ProbeResult::fail("timeout"),
    }
    let mut buf = [0u8; 256];
    loop {
        match timeout_at(deadline, sock.recv(&mut buf)).await {
            Ok(Ok(n)) => {
                if is_our_reply(buf.get(..n).unwrap_or_default(), seq, &token) {
                    return ProbeResult::ok(ms(start.elapsed()));
                }
            }
            Ok(Err(e)) => return ProbeResult::fail(code_at(Stage::Recv, &e)),
            Err(_) => return ProbeResult::fail("timeout"),
        }
    }
}

/// True for `fe80::/10`: the address needs a scope (the interface index).
pub(crate) fn is_link_local(a: Ipv6Addr) -> bool {
    a.segments()[0] & 0xffc0 == 0xfe80
}

/// Opens a non-blocking ICMPv6 ping socket bound to `iface`.
fn open(iface: &str) -> Result<Socket, &'static str> {
    let s = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::ICMPV6)).map_err(|e| code_at(Stage::Open, &e))?;
    s.set_nonblocking(true).map_err(|e| err_code(&e, "socket_failed"))?;
    s.bind_device(Some(iface.as_bytes())).map_err(|e| err_code(&e, "bind_failed"))?;
    Ok(s)
}

/// Echo request: header (identifier and checksum left 0, the kernel sets both) + token.
fn echo_request(seq: u16, token: &[u8; TOKEN_LEN]) -> [u8; HDR_LEN + TOKEN_LEN] {
    let mut p = [0u8; HDR_LEN + TOKEN_LEN];
    p[0] = ICMP6_ECHO_REQUEST;
    p[6..8].copy_from_slice(&seq.to_be_bytes());
    p[HDR_LEN..].copy_from_slice(token);
    p
}

/// True when `pkt` (ICMPv6 without IPv6 header) is the echo reply to our request.
fn is_our_reply(pkt: &[u8], seq: u16, token: &[u8; TOKEN_LEN]) -> bool {
    pkt.len() >= HDR_LEN + TOKEN_LEN
        && pkt[0] == ICMP6_ECHO_REPLY
        && pkt[1] == 0
        && pkt[6..8] == seq.to_be_bytes()
        && pkt[HDR_LEN..HDR_LEN + TOKEN_LEN] == token[..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::v6::is_local_error;

    #[test]
    fn reply_matching() {
        let token = [5u8; TOKEN_LEN];
        let mut r = echo_request(7, &token);
        assert!(!is_our_reply(&r, 7, &token), "our own request is not a reply");
        r[0] = ICMP6_ECHO_REPLY;
        assert!(is_our_reply(&r, 7, &token));
        assert!(!is_our_reply(&r, 8, &token));
        assert!(!is_our_reply(&r[..HDR_LEN + 2], 7, &token));
        let mut other = r;
        other[HDR_LEN + 3] ^= 1;
        assert!(!is_our_reply(&other, 7, &token));
        // An ICMPv4 echo reply (type 0) is not an ICMPv6 reply.
        r[0] = 0;
        assert!(!is_our_reply(&r, 7, &token));
    }

    #[test]
    fn link_local_needs_a_scope() {
        assert!(is_link_local("fe80::1".parse().unwrap()));
        assert!(is_link_local("febf::1".parse().unwrap()));
        assert!(!is_link_local("fec0::1".parse().unwrap()));
        assert!(!is_link_local("2001:db8::1".parse().unwrap()));
    }

    /// ADR 0012 rule 7: a probe that cannot leave the host fails with a local code, never as loss.
    #[tokio::test]
    async fn missing_device_is_a_local_error() {
        let r = ping("nosuchif0", "2001:db8::1".parse().unwrap(), Duration::from_millis(200)).await;
        assert!(!r.ok);
        let code = r.err.as_deref().unwrap_or_default();
        assert!(is_local_error(code), "a missing device or a ping-socket permission error is local, got {code}");
    }

    #[tokio::test]
    #[ignore = "needs real IPv6 network on wlo1"]
    async fn real_ping6() {
        let r = ping("wlo1", "2606:4700:4700::1111".parse().unwrap(), Duration::from_secs(1)).await;
        println!("ping6 public resolver: {r:?}");
        assert!(r.ok);
    }
}
