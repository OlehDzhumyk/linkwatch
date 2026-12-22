//! A STUN Binding request (RFC 8489) over UDP, bound to one interface (task 0225): the address and
//! port that a server on the internet sees for this path. IPv4 servers only.
//!
//! The answer is personal data. This module gives it only to its caller ([`super::public_addr`]
//! hashes it at once); no error text or log line here holds it. MESSAGE-INTEGRITY is not checked:
//! a Binding request without credentials gets none that can be checked. The transaction id is.

use super::bind::bind_socket;
use super::{err_code, random_bytes};
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;
use tokio::time::timeout;

/// The wait for one answer: a STUN server answers at once or not at all.
pub const STUN_TIMEOUT: Duration = Duration::from_secs(1);

/// The fixed value of every STUN message (RFC 8489 §5).
const MAGIC_COOKIE: u32 = 0x2112_a442;
const HEADER_LEN: usize = 20;
const BINDING_REQUEST: u16 = 0x0001;
const BINDING_SUCCESS: u16 = 0x0101;
const ATTR_XOR_MAPPED_ADDRESS: u16 = 0x0020;
const FAMILY_V4: u8 = 0x01;
const FAMILY_V6: u8 = 0x02;
/// The largest answer read: a Binding answer is about 60 to 100 bytes.
const MAX_ANSWER: usize = 548;

/// The 20-byte Binding request with transaction id `txid`: no attribute.
pub fn request(txid: &[u8; 12]) -> [u8; HEADER_LEN] {
    let mut m = [0u8; HEADER_LEN];
    m[..2].copy_from_slice(&BINDING_REQUEST.to_be_bytes());
    // m[2..4]: message length 0.
    m[4..8].copy_from_slice(&MAGIC_COOKIE.to_be_bytes());
    m[8..].copy_from_slice(txid);
    m
}

/// The XOR-MAPPED-ADDRESS of a Binding success answer to `txid`. The error is a short code and
/// never holds an address.
pub fn mapped(answer: &[u8], txid: &[u8; 12]) -> Result<SocketAddrV4, &'static str> {
    let head = answer.get(..HEADER_LEN).ok_or("short")?;
    if u16::from_be_bytes([head[0], head[1]]) != BINDING_SUCCESS || head[4..8] != MAGIC_COOKIE.to_be_bytes() {
        return Err("not_binding_success");
    }
    if head[8..] != txid[..] {
        return Err("other_transaction");
    }
    let len = usize::from(u16::from_be_bytes([head[2], head[3]]));
    let mut body = answer.get(HEADER_LEN..HEADER_LEN + len).ok_or("short")?;
    while body.len() >= 4 {
        let kind = u16::from_be_bytes([body[0], body[1]]);
        let alen = usize::from(u16::from_be_bytes([body[2], body[3]]));
        let value = body.get(4..4 + alen).ok_or("short")?;
        if kind == ATTR_XOR_MAPPED_ADDRESS {
            return xor_mapped(value);
        }
        // Attributes are padded to 4 bytes (RFC 8489 §14).
        body = body.get(4 + alen.div_ceil(4) * 4..).unwrap_or_default();
    }
    Err("no_mapped_address")
}

fn xor_mapped(v: &[u8]) -> Result<SocketAddrV4, &'static str> {
    match v.get(1) {
        Some(&FAMILY_V4) if v.len() >= 8 => {}
        Some(&FAMILY_V6) => return Err("ipv6_mapped"),
        _ => return Err("bad_mapped_address"),
    }
    let cookie = MAGIC_COOKIE.to_be_bytes();
    let port = u16::from_be_bytes([v[2], v[3]]) ^ u16::from_be_bytes([cookie[0], cookie[1]]);
    let ip = Ipv4Addr::from(u32::from_be_bytes([v[4], v[5], v[6], v[7]]) ^ MAGIC_COOKIE);
    Ok(SocketAddrV4::new(ip, port))
}

/// Sends one Binding request to `server` through `iface` and waits `wait` for the answer. The error
/// is a probe error code ([`super::is_local_error`] tells the ones that never left the host).
pub async fn binding(iface: &str, server: SocketAddrV4, wait: Duration) -> Result<SocketAddrV4, &'static str> {
    let sock = open(iface, server)?;
    let txid: [u8; 12] = random_bytes()[..12].try_into().unwrap_or_default();
    sock.send(&request(&txid)).await.map_err(|e| err_code(&e, "send_failed"))?;
    answer(&sock, &txid, wait).await
}

/// Where the answer comes from: the UDP socket, a script in tests.
trait Datagrams {
    fn recv(&self, buf: &mut [u8]) -> impl Future<Output = std::io::Result<usize>> + Send;
}

impl Datagrams for tokio::net::UdpSocket {
    fn recv(&self, buf: &mut [u8]) -> impl Future<Output = std::io::Result<usize>> + Send {
        tokio::net::UdpSocket::recv(self, buf)
    }
}

/// The answer to `txid`, at most `wait` from now. `timeout` takes a datagram that is ready also
/// when no time is left, so the loop looks at the deadline itself: a flood cannot hold it.
async fn answer(sock: &impl Datagrams, txid: &[u8; 12], wait: Duration) -> Result<SocketAddrV4, &'static str> {
    let mut buf = [0u8; MAX_ANSWER];
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        // Limit: when the host was too busy to run this task until the deadline, an answer that waits
        // behind another datagram is not read, and the result is `timeout`.
        if left.is_zero() {
            return Err("timeout");
        }
        let n = match timeout(left, sock.recv(&mut buf)).await {
            Ok(Ok(n)) => n,
            Ok(Err(e)) => return Err(err_code(&e, "recv_failed")),
            Err(_) => return Err("timeout"),
        };
        // A late answer to another request of this socket cannot come (one request per socket);
        // anything else that does not parse is not an answer: wait on.
        if let Ok(a) = mapped(&buf[..n], txid) {
            return Ok(a);
        }
    }
}

fn open(iface: &str, server: SocketAddrV4) -> Result<tokio::net::UdpSocket, &'static str> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).map_err(|e| err_code(&e, "socket_failed"))?;
    s.set_nonblocking(true).map_err(|e| err_code(&e, "socket_failed"))?;
    bind_socket(&s, iface)?;
    s.connect(&SockAddr::from(server)).map_err(|e| err_code(&e, "connect_failed"))?;
    let std_sock: std::net::UdpSocket = s.into();
    tokio::net::UdpSocket::from_std(std_sock).map_err(|e| err_code(&e, "socket_failed"))
}

#[cfg(test)]
#[path = "stun_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
mod flood_tests;
