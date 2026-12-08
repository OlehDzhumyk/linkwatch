//! The DNS resolver set of a path and its rotation (task 0224): which server, of which class, the
//! one DNS query of a slot asks.
//!
//! The class of an address comes from here only: the gateway of the path is the `router` (when
//! the lease names it, or it answered once on port 53), a server of the lease or of the upstream
//! `resolv.conf` is the `provider`, a configured or default server is `public`. A server is in one
//! class only. The query rate stays one per path per DNS slot: the set only chooses the server.
//!
//! The set is IPv4 (the probe and `ProbeResult.server` are IPv4, ADR 0012): an IPv6 resolver is
//! not in it, so its class is unknown, never good.

use crate::model::{DnsAnswer, DnsClass};
use std::collections::HashMap;
use std::net::Ipv4Addr;

/// Router rounds without a reply, while the gateway answers ICMP, before the gateway counts as
/// "no DNS listener" for the run. One try per gateway per router round: the paths on one gateway
/// ask it in the same second, so their losses are one try (`lw-run` `dns_slot::note_tries`). A
/// router round comes every `classes` DNS slots: with three classes and `dns_s = 10`, three tries
/// take about 90 s. Engineering estimate: one lost UDP query is common; three rounds without a
/// reply from a gateway that answers ping means no relay.
pub const ROUTER_DNS_TRIES: u32 = 3;

/// The provider and public servers that every path shares (the gateway is per path).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolverSet {
    /// Servers of the DHCP lease or of the upstream `resolv.conf`, in order.
    provider: Vec<Ipv4Addr>,
    /// `[targets] dns_servers`, else the defaults of the config; without the provider servers.
    public: Vec<Ipv4Addr>,
}

/// The server that one DNS query asks, and its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    pub class: DnsClass,
    pub server: Ipv4Addr,
    /// The host uses this server for its own names (`Sample::dns_used`): a provider server, or a
    /// router that the lease names. A public server or an unnamed gateway is for comparison.
    pub used: bool,
}

impl ResolverSet {
    /// A set from the lease servers `provider` and the public servers `public`. Duplicates go:
    /// a public server that the lease names is a provider server.
    pub fn new(provider: Vec<Ipv4Addr>, public: Vec<Ipv4Addr>) -> Self {
        let provider = unique(provider.into_iter());
        let public = unique(public.into_iter().filter(|a| !provider.contains(a)));
        Self { provider, public }
    }

    /// The lease (or the upstream `resolv.conf`) names `addr`.
    pub fn in_lease(&self, addr: Ipv4Addr) -> bool {
        self.provider.contains(&addr)
    }

    /// The classes of a path whose router resolver is `router` (its gateway, or `None`), each with
    /// its servers, in the order of the rotation. A class without servers is not here.
    pub fn classes(&self, router: Option<Ipv4Addr>) -> Vec<(DnsClass, Vec<Ipv4Addr>)> {
        let not_gw = |list: &[Ipv4Addr]| list.iter().filter(|a| Some(**a) != router).copied().collect::<Vec<_>>();
        let mut out = Vec::new();
        if let Some(r) = router {
            out.push((DnsClass::Router, vec![r]));
        }
        for (class, servers) in [(DnsClass::Provider, not_gw(&self.provider)), (DnsClass::Public, not_gw(&self.public))] {
            if !servers.is_empty() {
                out.push((class, servers));
            }
        }
        out
    }

    /// The server of the DNS round `round` (0, 1, 2, ...) of a path whose router resolver is
    /// `router`: the classes in turn, then the servers of the class in turn. `None` only without
    /// any server. The paths of one network have the same set and gateway, so they ask the same
    /// server in the same second (task 0303).
    pub fn pick(&self, router: Option<Ipv4Addr>, round: u64) -> Option<Pick> {
        let classes = self.classes(router);
        let k = u64::try_from(classes.len()).ok().filter(|k| *k > 0)?;
        let (class, servers) = classes.get(usize::try_from(round % k).ok()?)?;
        let n = u64::try_from(servers.len()).ok().filter(|n| *n > 0)?;
        let server = *servers.get(usize::try_from((round / k) % n).ok()?)?;
        let used = match class {
            DnsClass::Router => self.in_lease(server),
            DnsClass::Provider => true,
            DnsClass::Public => false,
        };
        Some(Pick { class: *class, server, used })
    }
}

fn unique(it: impl Iterator<Item = Ipv4Addr>) -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    for a in it {
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

/// Whether a gateway listens on port 53, as the router tries showed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Listener {
    /// Tries without a reply so far (while the gateway answered ICMP).
    Trying(u32),
    /// It replied once (any answer class): a router resolver for the run.
    Listens,
    /// [`ROUTER_DNS_TRIES`] tries without a reply: no router class for the run.
    Silent,
}

/// The router tries of every gateway of a run.
#[derive(Debug, Clone, Default)]
pub struct RouterDns {
    by_gateway: HashMap<Ipv4Addr, Listener>,
}

impl RouterDns {
    fn of(&self, gw: Ipv4Addr) -> Listener {
        self.by_gateway.get(&gw).copied().unwrap_or(Listener::Trying(0))
    }

    /// The gateway `gw` is a router resolver: the lease names it, or it replied once. Its query
    /// result is DNS evidence. A gateway still on trial is asked, but a lost try is no evidence.
    pub fn confirmed(&self, gw: Ipv4Addr, set: &ResolverSet) -> bool {
        set.in_lease(gw) || self.of(gw) == Listener::Listens
    }

    /// The router resolver of a path with the gateway `gw`: the gateway, unless it is silent.
    pub fn router_of(&self, gw: Option<Ipv4Addr>, set: &ResolverSet) -> Option<Ipv4Addr> {
        let gw = gw?;
        (set.in_lease(gw) || self.of(gw) != Listener::Silent).then_some(gw)
    }

    /// Notes the result of a query to the gateway `gw`: its answer class (`None`: no reply) and
    /// whether the gateway answered ICMP in the same tick. Any reply but a timeout confirms it; a
    /// try without a reply counts only while the gateway answers ICMP.
    pub fn note(&mut self, gw: Ipv4Addr, answer: Option<DnsAnswer>, gw_answered: bool) {
        let replied = answer.is_some_and(|a| a != DnsAnswer::Timeout);
        let next = match (self.of(gw), replied) {
            (Listener::Listens, _) | (_, true) => Listener::Listens,
            (Listener::Silent, false) => Listener::Silent,
            (Listener::Trying(n), false) if !gw_answered => Listener::Trying(n),
            (Listener::Trying(n), false) if n + 1 >= ROUTER_DNS_TRIES => Listener::Silent,
            (Listener::Trying(n), false) => Listener::Trying(n + 1),
        };
        self.by_gateway.insert(gw, next);
    }
}

#[cfg(test)]
#[path = "dns_set_tests.rs"]
mod tests;
