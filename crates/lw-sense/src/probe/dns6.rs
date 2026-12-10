//! DNS AAAA query over IPv6 transport, bound to one interface (task 0228, ADR 0012 `dns6`).
//!
//! The message and the reply checks are those of [`super::dns`]; only the query type (AAAA) and
//! the socket family differ. NOERROR and NXDOMAIN are both `ok`: the server answered. An answer
//! with AAAA records only (no A record for the name) is `ok` too.

use super::dns::{Reply, build_query_of, check_reply, rcode_name};
use super::v6::{Stage, code_at};
use super::{err_code, ms, random_bytes};
use crate::model::{DnsAnswer, ProbeResult};
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::time::Duration;
use tokio::time::{Instant, timeout_at};

const QTYPE_AAAA: u16 = 28;

/// What one AAAA query got: the probe status and the answer class (`None`: no reply to parse).
#[derive(Debug, Clone, PartialEq)]
pub struct Dns6Reply {
    pub result: ProbeResult,
    pub answer: Option<DnsAnswer>,
}

impl Dns6Reply {
    pub(crate) fn failed(code: &str, answer: Option<DnsAnswer>) -> Self {
        Self { result: ProbeResult::fail(code), answer }
    }
}

/// Sends one AAAA query for `name` to `[server]:53` through `iface` and waits up to `timeout`.
pub async fn query(iface: &str, server: Ipv6Addr, name: &str, timeout: Duration) -> Dns6Reply {
    let deadline = Instant::now() + timeout;
    let rnd = random_bytes();
    let id = u16::from_be_bytes([rnd[0], rnd[1]]);
    let Some(q) = build_query_of(id, name, QTYPE_AAAA) else {
        return Dns6Reply::failed("bad_name", None);
    };
    let sock = match open(iface, server) {
        Ok(s) => s,
        Err(code) => return Dns6Reply::failed(code, None),
    };
    let start = Instant::now();
    match timeout_at(deadline, sock.send(&q)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => return Dns6Reply::failed(code_at(Stage::Send, &e), None),
        Err(_) => return Dns6Reply::failed("timeout", Some(DnsAnswer::Timeout)),
    }
    let mut buf = [0u8; 1500];
    loop {
        match timeout_at(deadline, sock.recv(&mut buf)).await {
            Ok(Ok(n)) => {
                let pkt = buf.get(..n).unwrap_or_default();
                match check_reply(pkt, &q) {
                    Reply::Foreign => continue,
                    Reply::Answer(a) if a.is_answer() => {
                        return Dns6Reply { result: ProbeResult::ok(ms(start.elapsed())), answer: Some(a) };
                    }
                    Reply::Answer(a) => return Dns6Reply::failed(rcode_name(pkt[3] & 0x0f), Some(a)),
                }
            }
            Ok(Err(e)) => return Dns6Reply::failed(code_at(Stage::Recv, &e), None),
            Err(_) => return Dns6Reply::failed("timeout", Some(DnsAnswer::Timeout)),
        }
    }
}

fn open(iface: &str, server: Ipv6Addr) -> Result<tokio::net::UdpSocket, &'static str> {
    let s = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP)).map_err(|e| code_at(Stage::Open, &e))?;
    s.set_nonblocking(true).map_err(|e| err_code(&e, "socket_failed"))?;
    s.bind_device(Some(iface.as_bytes())).map_err(|e| err_code(&e, "bind_failed"))?;
    let scope = if super::icmp6::is_link_local(server) { crate::link::ifindex_sysfs(iface).unwrap_or(0) } else { 0 };
    s.connect(&SockAddr::from(SocketAddrV6::new(server, 53, 0, scope))).map_err(|e| err_code(&e, "connect_failed"))?;
    let std_sock: std::net::UdpSocket = s.into();
    tokio::net::UdpSocket::from_std(std_sock).map_err(|e| err_code(&e, "socket_failed"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::v6::is_local_error;

    #[test]
    fn query_asks_aaaa() {
        let q = build_query_of(0xabcd, "example.com", QTYPE_AAAA).unwrap();
        assert_eq!(q[q.len() - 4..], [0, 28, 0, 1], "QTYPE AAAA, QCLASS IN");
    }

    /// A reply with AAAA records only is an answer: the server answered (hard case "AAAA only").
    #[test]
    fn aaaa_only_reply_is_an_answer() {
        let q = build_query_of(0x2222, "example.com", QTYPE_AAAA).unwrap();
        let mut r = q.clone();
        r[2] |= 0x80;
        r[3] = 0x80;
        r[6..8].copy_from_slice(&1u16.to_be_bytes());
        r.extend_from_slice(&[0xc0, 0x0c, 0, 28, 0, 1, 0, 0, 0, 60, 0, 16]);
        r.extend_from_slice(&[0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(check_reply(&r, &q), Reply::Answer(DnsAnswer::Ok));
    }

    #[tokio::test]
    async fn missing_device_is_a_local_error() {
        let r = query("nosuchif0", "2001:db8::53".parse().unwrap(), "example.com", Duration::from_millis(200)).await;
        let code = r.result.err.as_deref().unwrap_or_default();
        assert!(is_local_error(code), "got {code}");
        assert_eq!(r.answer, None, "no reply to parse");
    }
}
