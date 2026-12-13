//! VPN and tunnel interfaces, and whether the kernel sends internet traffic through one. `check`
//! and the run use the same list of tunnels.

use super::text;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::path::Path;

/// Name prefixes of common VPN and tunnel interfaces.
const PREFIXES: [&str; 11] = ["tun", "tap", "wg", "tailscale", "ppp", "zt", "nordlynx", "proton", "ipsec", "vti", "gpd"];
/// `/sys/class/net/<if>/type` of a TUN or WireGuard interface (`ARPHRD_NONE`) and of PPP.
const TUNNEL_TYPES: [&str; 2] = ["65534", "512"];
/// Documentation addresses (RFC 5737, RFC 3849): no host has an own route to them, so the kernel
/// answers with the route of the internet.
const INTERNET: [IpAddr; 2] = [IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)), IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1))];

/// A virtual interface (no device behind it) with the name or the type of a tunnel. A mobile modem
/// has the type of a TUN interface, but also a device.
fn is_tunnel(net: &Path, name: &str) -> bool {
    let dir = net.join(name);
    if dir.join("device").exists() {
        return false;
    }
    PREFIXES.iter().any(|p| name.starts_with(p)) || text(&dir, "type").is_some_and(|t| TUNNEL_TYPES.contains(&t.as_str()))
}

/// The tunnels below `net` (`/sys/class/net`) that are not down and not monitored, sorted. None:
/// the directory is not there.
pub fn tunnels_up(net: &Path, monitored: &[String]) -> Option<Vec<String>> {
    let mut found: Vec<String> = std::fs::read_dir(net)
        .ok()?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| !monitored.contains(n) && is_tunnel(net, n))
        .filter(|n| text(&net.join(n), "operstate").is_none_or(|s| s != "down"))
        .collect();
    found.sort();
    Some(found)
}

/// The VPN state of the host: the one rule of the run (counters of 10 s), the host sample and `check`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VpnState {
    /// A tunnel (not a monitored one) is up.
    pub(crate) tunnel_up: bool,
    /// The kernel sends internet traffic through such a tunnel. None: it cannot tell. Without a
    /// tunnel there is no VPN, whatever the routes say.
    pub(crate) default_route: Option<bool>,
}

/// The VPN state below `net` (`/sys/class/net`). None: the directory is not there. `egress` is
/// not asked when no tunnel is up.
pub(crate) fn state(net: &Path, monitored: &[String], egress: &mut dyn FnMut() -> Option<Vec<String>>) -> Option<VpnState> {
    let tunnels = tunnels_up(net, monitored)?;
    let default_route = if tunnels.is_empty() { Some(false) } else { egress().map(|used| used.iter().any(|i| tunnels.contains(i))) };
    Some(VpnState { tunnel_up: !tunnels.is_empty(), default_route })
}

/// The interfaces that the kernel would use for the internet, over IPv4 and IPv6. It follows the
/// policy rules (a VPN with an own routing table). No packet is sent. None: it cannot tell.
pub(crate) fn egress() -> Option<Vec<String>> {
    let mut out = Vec::new();
    for to in INTERNET {
        let Some(source) = source_toward(to).ok()? else { continue };
        out.push(owner_of(source)?);
    }
    Some(out)
}

/// The source address of this host towards `to`: a UDP `connect` only looks up the route. None: no
/// route (or no IPv6 at all).
pub(super) fn source_toward(to: IpAddr) -> io::Result<Option<IpAddr>> {
    let any: IpAddr = if to.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
    let found = UdpSocket::bind(SocketAddr::new(any, 0)).and_then(|s| {
        s.connect(SocketAddr::new(to, 9))?;
        Ok(s.local_addr()?.ip())
    });
    match found {
        Ok(source) => Ok(Some(source)),
        Err(e) if matches!(e.raw_os_error(), Some(libc::ENETUNREACH | libc::EHOSTUNREACH | libc::EADDRNOTAVAIL | libc::EAFNOSUPPORT)) => {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

/// The interface that has the address `ip`.
pub(super) fn owner_of(ip: IpAddr) -> Option<String> {
    let has = |a: &nix::sys::socket::SockaddrStorage| match ip {
        IpAddr::V4(v4) => a.as_sockaddr_in().is_some_and(|s| s.ip() == v4),
        IpAddr::V6(v6) => a.as_sockaddr_in6().is_some_and(|s| s.ip() == v6),
    };
    nix::ifaddrs::getifaddrs().ok()?.find(|i| i.address.as_ref().is_some_and(has)).map(|i| i.interface_name)
}
