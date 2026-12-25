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

use super::bind::bind_socket;
use super::echo::{Echoed, deadline_after, echo, echo_in_tick};
use super::late::EchoAt;
use super::v6::{Stage, code_at};
use super::{err_code, random_bytes};
use crate::model::ProbeResult;
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::time::Duration;

const ICMP6_ECHO_REQUEST: u8 = 128;
const ICMP6_ECHO_REPLY: u8 = 129;
const TOKEN_LEN: usize = 16;
const HDR_LEN: usize = 8;

/// Sends one ICMPv6 echo to `dst` through `iface` and waits up to `timeout`.
pub async fn ping(iface: &str, dst: Ipv6Addr, timeout: Duration) -> ProbeResult {
    let deadline = deadline_after(timeout);
    let sock = match open_to(iface, dst) {
        Ok(s) => s,
        Err(code) => return ProbeResult::fail(code),
    };
    let (pkt, is_ours) = request();
    echo(sock, &pkt, deadline, is_ours).await
}

/// As [`ping`], with the same result, and with the detail that only a probe of the tick keeps (task 0668).
pub async fn ping_in_tick(iface: &str, dst: Ipv6Addr, timeout: Duration, at: EchoAt) -> Echoed {
    let deadline = deadline_after(timeout);
    let sock = match open_to(iface, dst) {
        Ok(s) => s,
        Err(code) => return Echoed::not_sent(code),
    };
    let (pkt, is_ours) = request();
    echo_in_tick(sock, &pkt, deadline, is_ours, at).await
}

/// A socket through `iface` that gives only the answers of `dst`.
fn open_to(iface: &str, dst: Ipv6Addr) -> Result<Socket, &'static str> {
    let sock = open(iface)?;
    let scope = if is_link_local(dst) { crate::link::ifindex_sysfs(iface).known().unwrap_or(0) } else { 0 };
    // Connecting gives hard ICMPv6 errors (prohibited, port unreachable) as a recv error instead of a timeout.
    sock.connect(&SockAddr::from(SocketAddrV6::new(dst, 0, 0, scope))).map_err(|e| err_code(&e, "connect_failed"))?;
    Ok(sock)
}

/// A new echo request, and the check for its answer.
fn request() -> ([u8; HDR_LEN + TOKEN_LEN], impl Fn(&[u8]) -> bool + Send + Sync + 'static) {
    let token = random_bytes();
    let seq = u16::from_be_bytes([token[0], token[1]]);
    (echo_request(seq, &token), move |pkt: &[u8]| is_our_reply(pkt, seq, &token))
}

/// True for `fe80::/10`: the address needs a scope (the interface index).
pub(crate) fn is_link_local(a: Ipv6Addr) -> bool {
    a.segments()[0] & 0xffc0 == 0xfe80
}

/// Opens a non-blocking ICMPv6 ping socket bound to `iface`.
fn open(iface: &str) -> Result<Socket, &'static str> {
    let s = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::ICMPV6)).map_err(|e| code_at(Stage::Open, &e))?;
    s.set_nonblocking(true).map_err(|e| err_code(&e, "socket_failed"))?;
    bind_socket(&s, iface)?;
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
