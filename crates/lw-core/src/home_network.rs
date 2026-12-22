//! Is this the home network? (task 0570, docs/design/home-mode.md §6.) The only place of these rules:
//! the state of one path (H1-H8), the state of one request (the four request rules), and "full
//! access for everyone" (E1-E5). [`same_target`](crate::target_network::same_target) is too weak here:
//! it takes the gateway IP and the subnet when a MAC is unknown.
//!
//! The first two only renew a sign-in that exists. E1-E5 give access, so each unknown fact is "no".

mod setup;
mod subnet;

use crate::limits::HOME_READ_MAX_AGE_NS;
use crate::model::{HomeFacts, HomePath, HomeRecord, IfaceRole, ScanReport, WifiPassword, mac_octets};
use serde::Serialize;
pub use setup::{Blocker, Change, Offer, SetUp};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use subnet::Subnet;

/// The state of a path or of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum HomeState {
    /// Home mode is off.
    Off,
    Home,
    /// The home Wi-Fi with another router MAC: a new router, or a copy of the network.
    RouterChanged,
    Away,
    /// The router MAC is not known now.
    Unknown,
}

/// Who asks.
#[derive(Debug, Clone, Copy)]
pub struct HomeRequest {
    /// A host request: a `host` key, or the owner token as Bearer, from this host. The web layer
    /// decides it (`lw_web::caller`).
    pub host: bool,
    pub peer: IpAddr,
    /// The own address of the connection. None: not known.
    pub local: Option<IpAddr>,
}

/// The route from the own address of a connection back to its peer, as the kernel answers now.
#[derive(Debug, Clone, Copy)]
pub struct RouteBack<'a> {
    pub iface: &'a str,
    /// The route goes through a gateway, so the peer is not on the network of the interface.
    pub via_gateway: bool,
}

/// The record, the facts and the time that the rules read.
#[derive(Debug, Clone, Copy)]
pub struct HomeView<'a> {
    /// None: no record, or a bad one.
    pub record: Option<&'a HomeRecord>,
    pub facts: &'a HomeFacts,
    /// The last scan of each interface (`LiveSnapshot::last_scan`): the security for H4 and H7.
    pub scans: &'a BTreeMap<String, ScanReport>,
    /// The boot clock, read after `facts`: facts from the future are unknown.
    pub now_boot_ns: u64,
}

impl<'a> HomeView<'a> {
    /// The record while home mode is on (H1).
    fn active(&self) -> Option<&'a HomeRecord> {
        self.record.filter(|r| r.enabled)
    }

    /// The state of one path: the rows H1-H8.
    #[must_use]
    pub fn path_state(&self, path: &HomePath) -> HomeState {
        let Some(record) = self.active() else { return HomeState::Off };
        let Some(mac) = path.gateway_mac.as_deref().and_then(mac_octets).filter(|_| self.fresh()) else {
            return HomeState::Unknown;
        };
        let same_router = record.gateway_mac.as_deref().and_then(mac_octets) == Some(mac);
        // An empty SSID is a hidden one: not known.
        let known_ssid = path.ssid.as_ref().is_some_and(|s| !s.is_empty() && record.ssids.contains(s));
        match path.role {
            IfaceRole::Ethernet if same_router => HomeState::Home,
            IfaceRole::Wifi if known_ssid && !same_router => HomeState::RouterChanged,
            IfaceRole::Wifi if known_ssid && !self.known_without_password(path) => HomeState::Home,
            IfaceRole::Wifi | IfaceRole::Ethernet | IfaceRole::Other => HomeState::Away,
        }
    }

    /// The facts are not older than [`HOME_READ_MAX_AGE_NS`].
    fn fresh(&self) -> bool {
        let age = self.facts.read_boot_ns.and_then(|read| self.now_boot_ns.checked_sub(read));
        age.is_some_and(|a| a <= HOME_READ_MAX_AGE_NS)
    }

    /// The last scan shows the joined access point without a safe password. No entry: not known.
    fn known_without_password(&self, path: &HomePath) -> bool {
        self.joined_password(path) == Some(false)
    }

    /// Whether the joined access point asks for a password, from the last scan. None: the scan does not
    /// have it, or has no security for it.
    fn joined_password(&self, path: &HomePath) -> Option<bool> {
        let joined = path.bssid.as_deref().and_then(mac_octets)?;
        let entries = self.scans.get(&path.iface).map_or(&[][..], |r| &r.bss);
        let of_joined = entries.iter().filter(|b| mac_octets(&b.bssid) == Some(joined));
        let labels = of_joined.filter_map(|b| b.security.as_deref());
        labels.map(|label| !matches!(label, "Open" | "OWE" | "WEP")).reduce(|a, b| a && b)
    }

    /// The state of one request: the four request rules.
    #[must_use]
    pub fn request_state(&self, req: &HomeRequest) -> HomeState {
        if self.active().is_none() {
            return HomeState::Off;
        }
        if req.host {
            return self.best_state();
        }
        self.lan_path(req).map_or(HomeState::Away, |(path, _)| self.path_state(path))
    }

    /// Rule 1: the best state of all paths.
    fn best_state(&self) -> HomeState {
        let states: Vec<HomeState> = self.facts.paths.iter().map(|p| self.path_state(p)).collect();
        let order = [HomeState::Home, HomeState::RouterChanged, HomeState::Away];
        order.into_iter().find(|s| states.contains(s)).unwrap_or(HomeState::Unknown)
    }

    /// Rules 2 and 3: the path that owns the local address, and its subnet with the peer in it. None
    /// (rule 4) for a peer that is any own address (a local user or a proxy on this host), for an
    /// own-address list that is not known, and for a local address that two interfaces have.
    /// Loopback needs no check of its own: it is in the subnet of no path.
    fn lan_path(&self, req: &HomeRequest) -> Option<(&'a HomePath, Subnet)> {
        let own = self.facts.own_addrs.as_deref()?;
        let (peer, local) = (v4(req.peer)?, v4(req.local?)?);
        if own.iter().any(|a| a.ip == peer) {
            return None;
        }
        let mut owners = own.iter().filter(|a| a.ip == local).map(|a| a.iface.as_str());
        let iface = owners.next()?;
        if owners.any(|other| other != iface) {
            return None;
        }
        let path = self.facts.paths.iter().find(|p| p.iface == iface)?;
        let net = Subnet::of(path.ip?, path.prefix?)?;
        (net.has(peer) && net.has(local)).then_some((path, net))
    }

    /// "Full access for everyone": E1-E5 for a request without a valid `host` or `full` key. `owner` is
    /// the fingerprint of the owner token of the service (None: it has no token), `route` the route
    /// back to the peer (None: no answer). E6 and E7 are rules of the web layer (task 0576).
    #[must_use]
    pub fn everyone(&self, req: &HomeRequest, owner: Option<&str>, route: Option<RouteBack<'_>>) -> bool {
        // E1, and E2: request rule 3 applies.
        let chosen = self.active().is_some_and(|r| r.everyone_on(owner));
        let (Some((_, net)), Some(own), Some(peer), true) = (self.lan_path(req), &self.facts.own_addrs, v4(req.peer), chosen) else {
            return false;
        };
        // Every interface with an address in the subnet, the one of the request too: the kernel can
        // take the packet on each of them.
        let addrs = own.iter().filter(|a| net.may_overlap(a.ip, a.prefix)).map(|a| a.iface.as_str());
        let of_paths = self.facts.paths.iter().filter(|p| p.ip.is_some_and(|ip| net.may_overlap(ip, p.prefix)));
        let near: Vec<&str> = addrs.chain(of_paths.map(|p| p.iface.as_str())).collect();
        near.iter().all(|iface| self.safe_for_everyone(iface, peer)) && route.is_some_and(|r| !r.via_gateway && near.contains(&r.iface))
    }

    /// E2-E5 for one interface in the subnet: a measured path that is `home`, with a password if it is
    /// Wi-Fi, and `peer` is not its router.
    fn safe_for_everyone(&self, iface: &str, peer: Ipv4Addr) -> bool {
        let Some(path) = self.facts.paths.iter().find(|p| p.iface == iface) else { return false };
        let closed = path.role == IfaceRole::Ethernet || path.password == WifiPassword::Yes;
        let not_router = |gateway: Option<Ipv4Addr>| gateway.is_some_and(|g| g != peer);
        self.path_state(path) == HomeState::Home && closed && not_router(path.gateway_ip) && not_router(path.route_gateway_ip)
    }
}

/// The IPv4 address; `::ffff:a.b.c.d` is one too (`listen = "[::]"`).
fn v4(ip: IpAddr) -> Option<Ipv4Addr> {
    crate::model::as_v4(ip.to_canonical())
}

#[cfg(test)]
mod tests;
