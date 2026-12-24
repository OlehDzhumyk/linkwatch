//! SSDP: finds the UPnP IGD description URL of the gateway, and of no other host.

use crate::BadAnswer;
use anyhow::Context;
use lw_config::parse_http_url;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;
use tokio::net::UdpSocket;

const UPNP_IGD_TYPES: [&str; 2] =
    ["urn:schemas-upnp-org:device:InternetGatewayDevice:1", "urn:schemas-upnp-org:device:InternetGatewayDevice:2"];

/// Discovers the gateway's UPnP IGD device description URL and optional SSDP `SERVER` header.
pub(crate) async fn discover_igd_meta(gateway: Ipv4Addr, timeout: Duration) -> anyhow::Result<(String, Option<String>)> {
    let sock = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))).await.context("bind UDP for SSDP")?;
    let half = (timeout / 2).max(Duration::from_millis(500));

    // Try direct unicast to the gateway first (no LAN multicast noise).
    for st in UPNP_IGD_TYPES {
        let msg = format!("M-SEARCH * HTTP/1.1\r\nHOST: {gateway}:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {st}\r\n\r\n");
        let _ = sock.send_to(msg.as_bytes(), SocketAddr::V4(SocketAddrV4::new(gateway, 1900))).await;
    }
    let mut answered = false;
    if let Some(hit) = recv_ssdp_location(&sock, gateway, half, &mut answered).await {
        return Ok(hit);
    }

    // Fallback: standard SSDP multicast, filtering replies strictly to the router IP.
    let mcast = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900));
    for st in UPNP_IGD_TYPES {
        let msg = format!("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {st}\r\n\r\n");
        let _ = sock.send_to(msg.as_bytes(), mcast).await;
    }
    if let Some(hit) = recv_ssdp_location(&sock, gateway, half, &mut answered).await {
        return Ok(hit);
    }
    Err(no_location(gateway, answered))
}

/// The error of a search without an address. `answered`: the gateway sent a reply that is not usable, so it is
/// not silent.
fn no_location(gateway: Ipv4Addr, answered: bool) -> anyhow::Error {
    if answered {
        return BadAnswer(format!("SSDP response of {gateway} without a usable LOCATION")).into();
    }
    anyhow::anyhow!("no UPnP IGD SSDP response from {gateway}")
}

/// Discovers the gateway's UPnP IGD device description URL via SSDP M-SEARCH.
pub async fn discover_igd(gateway: Ipv4Addr, timeout: Duration) -> anyhow::Result<String> {
    discover_igd_meta(gateway, timeout).await.map(|(loc, _)| loc)
}

/// Waits for a usable reply. `answered`: the gateway sent one that is not usable.
async fn recv_ssdp_location(sock: &UdpSocket, gateway: Ipv4Addr, wait: Duration, answered: &mut bool) -> Option<(String, Option<String>)> {
    let deadline = tokio::time::Instant::now() + wait;
    let mut buf = [0u8; 4096];
    while tokio::time::Instant::now() < deadline {
        let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(rem, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, from))) => {
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(loc) = ssdp_location(&text, gateway) {
                    return Some((loc, ssdp_server(&text)));
                }
                *answered |= from.ip() == gateway;
            }
            _ => break,
        }
    }
    None
}

fn ssdp_server(resp: &str) -> Option<String> {
    for line in resp.lines() {
        let Some((name, val)) = line.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("SERVER") {
            let s = val.trim();
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

/// Extracts a `LOCATION` HTTP URL from an SSDP reply only if its host equals `gateway`.
pub fn ssdp_location(resp: &str, gateway: Ipv4Addr) -> Option<String> {
    let gw_str = gateway.to_string();
    for line in resp.lines() {
        let Some((name, val)) = line.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("LOCATION") {
            let loc = val.trim();
            if let Ok(u) = parse_http_url(loc)
                && u.host == gw_str
            {
                return Some(loc.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0667: a reply of the gateway without a usable address is an answer; one of another host is not.
    #[tokio::test]
    async fn a_reply_without_an_address_is_an_answer_of_the_gateway_only() {
        let from = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        for (gateway, want) in [(Ipv4Addr::LOCALHOST, true), (Ipv4Addr::new(192, 0, 2, 1), false)] {
            let sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            from.send_to(b"HTTP/1.1 200 OK\r\nST: x\r\n\r\n", sock.local_addr().unwrap()).await.unwrap();
            let mut answered = false;
            assert_eq!(recv_ssdp_location(&sock, gateway, Duration::from_millis(300), &mut answered).await, None);
            assert_eq!(answered, want, "{gateway}");
            assert_eq!(no_location(gateway, answered).is::<BadAnswer>(), want, "{gateway}");
        }
    }
}
