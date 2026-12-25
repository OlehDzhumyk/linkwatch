//! SSDP: finds the UPnP IGD description URL of the gateway, and of no other host.

use crate::BadAnswer;
use anyhow::Context;
use lw_config::parse_http_url;
use lw_model::NoFactCause;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;
use tokio::net::UdpSocket;

const UPNP_IGD_TYPES: [&str; 2] =
    ["urn:schemas-upnp-org:device:InternetGatewayDevice:1", "urn:schemas-upnp-org:device:InternetGatewayDevice:2"];

/// What the search answer of the gateway says. All of it is from one reply: two devices can answer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Found {
    /// The URL of the device description.
    pub(crate) location: String,
    pub(crate) server: Option<String>,
    /// `BOOTID.UPNP.ORG` (task 0687), or why there is none.
    pub(crate) restart_number: Result<u32, NoFactCause>,
}

/// Discovers the gateway's UPnP IGD device description URL.
pub(crate) async fn discover_igd_meta(gateway: Ipv4Addr, timeout: Duration) -> anyhow::Result<Found> {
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

/// Waits for a usable reply. `answered`: the gateway sent one that is not usable.
async fn recv_ssdp_location(sock: &UdpSocket, gateway: Ipv4Addr, wait: Duration, answered: &mut bool) -> Option<Found> {
    let deadline = tokio::time::Instant::now() + wait;
    let mut buf = [0u8; 4096];
    while tokio::time::Instant::now() < deadline {
        let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(rem, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, from))) => {
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(found) = found_in(&text, from.ip(), gateway) {
                    return Some(found);
                }
                *answered |= from.ip() == gateway;
            }
            _ => break,
        }
    }
    None
}

/// The reply `text` of the device `from`, if it names the description of the gateway.
fn found_in(text: &str, from: IpAddr, gateway: Ipv4Addr) -> Option<Found> {
    let location = ssdp_location(text, gateway)?;
    // Another device can name the address of the gateway, but its restart is not the one of the router.
    let restart_number = if from == gateway { ssdp_restart_number(text) } else { Err(NoFactCause::NoAnswer) };
    Some(Found { location, server: ssdp_server(text), restart_number })
}

fn ssdp_server(resp: &str) -> Option<String> {
    ssdp_header(resp, "SERVER").filter(|text| !text.is_empty()).map(str::to_string)
}

/// The number that the router should raise at each restart (UPnP Device Architecture 1.1). Version 1.0 has none.
fn ssdp_restart_number(resp: &str) -> Result<u32, NoFactCause> {
    ssdp_header(resp, "BOOTID.UPNP.ORG").ok_or(NoFactCause::NotOffered)?.parse().map_err(|_| NoFactCause::NoValue)
}

fn ssdp_header<'a>(resp: &'a str, name: &str) -> Option<&'a str> {
    resp.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.trim().eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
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

    /// Task 0687, H4: the number is of the reply that gives the address. The first usable reply wins, so a second
    /// device does not mix its number in, and a reply without the header is "the router has none".
    #[tokio::test]
    async fn the_restart_number_is_of_the_reply_with_the_address() {
        let from = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let usable = |boot: &str| format!("HTTP/1.1 200 OK\r\nLOCATION: http://127.0.0.1:5000/d.xml\r\n{boot}\r\n");
        let other = "HTTP/1.1 200 OK\r\nLOCATION: http://192.0.2.7/d.xml\r\nBOOTID.UPNP.ORG: 99\r\n\r\n".to_string();
        let rows = [
            (vec![other.clone(), usable("BOOTID.UPNP.ORG: 7\r\n")], Ok(7)),
            (vec![usable("bootid.upnp.org:0\r\n"), usable("BOOTID.UPNP.ORG: 8\r\n")], Ok(0)),
            (vec![usable(""), other], Err(NoFactCause::NotOffered)),
            (vec![usable("BOOTID.UPNP.ORG: -1\r\n")], Err(NoFactCause::NoValue)),
            (vec![usable("BOOTID.UPNP.ORG:\r\n")], Err(NoFactCause::NoValue)),
        ];
        for (replies, want) in rows {
            let sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            for reply in &replies {
                from.send_to(reply.as_bytes(), sock.local_addr().unwrap()).await.unwrap();
            }
            let found = recv_ssdp_location(&sock, Ipv4Addr::LOCALHOST, Duration::from_millis(500), &mut false).await.unwrap();
            assert_eq!(found.restart_number, want, "{replies:?}");
        }
        // Another device sends the address of the gateway: its number is not the one of the router.
        let found = |from: [u8; 4]| found_in(&usable("BOOTID.UPNP.ORG: 7\r\n"), from.into(), Ipv4Addr::LOCALHOST).unwrap();
        assert_eq!(found([127, 0, 0, 1]).restart_number, Ok(7));
        assert_eq!(found([192, 0, 2, 7]).restart_number, Err(NoFactCause::NoAnswer));
    }
}
