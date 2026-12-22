//! "Full access for everyone" (tasks 0570 and 0576, docs/design/home-mode.md §6): the rules E1-E7. This
//! function alone decides if a request without a key gets access, and each unknown fact is "no".

use super::{HomeRequest, HomeState, HomeView, v4};
use crate::model::{HomePath, IfaceRole, WifiPassword};
use std::net::Ipv4Addr;

/// The route from the own address of a connection back to its peer, as the kernel answers now.
#[derive(Debug, Clone, Copy)]
pub struct RouteBack<'a> {
    pub iface: &'a str,
    /// The route goes through a gateway, so the peer is not on the network of the interface.
    pub via_gateway: bool,
}

/// One request without a valid `host` or `full` key, as the web layer sees it.
#[derive(Debug, Clone, Copy)]
pub struct EveryoneAsk<'a> {
    pub request: HomeRequest,
    /// The fingerprint of the owner token of the service. None: it has no token.
    pub owner: Option<&'a str>,
    /// E6: `Host` names this host, and no header of a proxy is there.
    pub direct: bool,
    /// E7: GET, HEAD, or the origin and the body type of this UI.
    pub same_origin: bool,
}

/// The first rule that says no, in the order of the check. The route is the last one: only then is the
/// kernel asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// E1: the choice is off, or the service has no token, or another one.
    ChoiceOff,
    /// E2: the request does not come from the home network.
    NotFromHome,
    /// E3: a Wi-Fi of the subnet has no password, or this is not known.
    WifiPassword,
    /// E4: the peer is a router of the subnet, or a router is not known.
    Router,
    /// E5: an interface of the subnet is not a path that is `home`.
    OtherInterface,
    /// E6: a wrong `Host`, or a proxy.
    NotDirect,
    /// E7: a change without the origin or the body type of this UI.
    OtherOrigin,
    /// E5: the answer does not leave by a home path of the subnet, or the kernel gave no route.
    Route,
}

impl HomeView<'_> {
    /// Whether the request gets the "everyone" column of §3. `route`: the route back to the peer; None:
    /// not asked yet, or no answer. [`Refusal::Route`] with None says that every other rule holds.
    pub fn everyone(&self, ask: &EveryoneAsk<'_>, route: Option<RouteBack<'_>>) -> Result<(), Refusal> {
        let or = |holds: bool, no: Refusal| if holds { Ok(()) } else { Err(no) };
        or(self.active().is_some_and(|r| r.everyone_on(ask.owner)), Refusal::ChoiceOff)?;
        // A host request has a key of its own, and rule 1 is not the rule of a peer.
        let from = self.lan_path(&ask.request).filter(|(path, _)| !ask.request.host && self.path_state(path) == HomeState::Home);
        let (Some((_, net)), Some(own), Some(peer)) = (from, &self.facts.own_addrs, v4(ask.request.peer)) else {
            return Err(Refusal::NotFromHome);
        };
        // Every interface with an address in the subnet, the one of the request too: the kernel can
        // take the packet on each of them.
        let addrs = own.iter().filter(|a| net.may_overlap(a.ip, a.prefix)).map(|a| a.iface.as_str());
        let of_paths = self.facts.paths.iter().filter(|p| p.ip.is_some_and(|ip| net.may_overlap(ip, p.prefix)));
        let near: Vec<&str> = addrs.chain(of_paths.map(|p| p.iface.as_str())).collect();
        let paths: Vec<Option<&HomePath>> = near.iter().map(|i| self.facts.paths.iter().find(|p| p.iface == *i)).collect();
        let known = || paths.iter().flatten();
        or(known().all(|p| p.role != IfaceRole::Wifi || p.password == WifiPassword::Yes), Refusal::WifiPassword)?;
        let not_peer = |gateway: Option<Ipv4Addr>| gateway.is_some_and(|g| g != peer);
        or(known().all(|p| not_peer(p.gateway_ip) && not_peer(p.route_gateway_ip)), Refusal::Router)?;
        or(paths.iter().all(|p| p.is_some_and(|p| self.path_state(p) == HomeState::Home)), Refusal::OtherInterface)?;
        or(ask.direct, Refusal::NotDirect)?;
        or(ask.same_origin, Refusal::OtherOrigin)?;
        or(route.is_some_and(|r| !r.via_gateway && near.contains(&r.iface)), Refusal::Route)
    }
}
