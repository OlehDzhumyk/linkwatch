//! The known state of the monitored interfaces. A kernel fact that changes it gives an event; a
//! repeat gives nothing. Facts of other interfaces are dropped.

use super::parse::Kernel;
use crate::model::{IpFamily, RtnlChange, RtnlEvent, names_device};
use std::collections::{BTreeMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::net::IpAddr;

const IFF_UP: u32 = 0x1;
/// IPv6 addresses of a smaller scope (link-local, host) come and go with every link change.
const RT_SCOPE_UNIVERSE: u8 = 0;
// Neighbour states <linux/neighbour.h>. The other states (DELAY, PROBE, INCOMPLETE) are steps of a
// check and say neither.
const NUD_REACHABLE: u16 = 0x02;
const NUD_STALE: u16 = 0x04;
const NUD_FAILED: u16 = 0x20;
const NUD_PERMANENT: u16 = 0x80;

#[derive(Debug, Clone, Copy)]
struct Neighbour {
    reachable: bool,
    mac_hash: Option<u64>,
}

/// One monitored interface.
#[derive(Debug, Default)]
struct Path {
    name: String,
    /// None: no kernel interface has the name now.
    index: Option<u32>,
    carrier: bool,
    addrs: HashSet<IpAddr>,
    /// Default routes by family and metric.
    routes: BTreeMap<(IpFamily, u32), Option<IpAddr>>,
    /// The last gateway of each family. It stays after the route is gone, so a `FAILED` entry that
    /// follows the loss of the route is still known as the gateway.
    gateways: BTreeMap<IpFamily, IpAddr>,
    neighbours: BTreeMap<IpFamily, Neighbour>,
}

pub(super) struct Tracker {
    paths: Vec<Path>,
    /// Random key of the MAC hash (as `lan::DeviceCounter`): the hash says "same device" only.
    salt: RandomState,
}

impl Tracker {
    pub(super) fn new(ifaces: &[String]) -> Self {
        let paths = ifaces.iter().map(|n| Path { name: n.clone(), ..Path::default() }).collect();
        Self { paths, salt: RandomState::new() }
    }

    /// Moves the state to a snapshot of the kernel and returns the differences, as the changes that
    /// the lost messages would have given. A difference that came and went inside the loss is not
    /// there. The first snapshot (empty state) gives events that the caller drops.
    pub(super) fn reset(&mut self, facts: Vec<Kernel>) -> Vec<RtnlEvent> {
        let paths = self.paths.iter().map(|p| Path { name: p.name.clone(), gateways: p.gateways.clone(), ..Path::default() }).collect();
        let mut snapshot = Tracker { paths, salt: self.salt.clone() };
        let mut unused = Vec::new();
        for f in facts {
            snapshot.apply(f, &mut unused);
        }
        let mut changes = Vec::new();
        for (path, new) in self.paths.iter_mut().zip(snapshot.paths) {
            path.become_like(new, &mut changes);
        }
        changes
    }

    pub(super) fn apply(&mut self, fact: Kernel, out: &mut Vec<RtnlEvent>) {
        match fact {
            Kernel::Link { gone: true, index, .. } => {
                if let Some(p) = self.by_index(index) {
                    p.detach(out);
                }
            }
            Kernel::Link { index, flags, name, carrier, .. } => self.link(index, flags, name.as_deref(), carrier, out),
            Kernel::Addr { gone, index, scope, addr } => {
                if let Some(p) = self.by_index(index)
                    && (addr.is_ipv4() || scope == RT_SCOPE_UNIVERSE)
                {
                    p.address(gone, addr, out);
                }
            }
            Kernel::DefaultRoute { gone, index, family, metric, gateway } => {
                if let Some(p) = self.by_index(index) {
                    p.route(gone, (family, metric), gateway, out);
                }
            }
            Kernel::Neigh { index, addr, state, mac } => {
                // The hash hides which MAC it was, so the rule comes before it (task 0648).
                let hash = mac.filter(|m| names_device(*m)).map(|m| self.salt.hash_one(m));
                if let Some(p) = self.by_index(index) {
                    p.neighbour(addr, state, hash, out);
                }
            }
        }
    }

    fn by_index(&mut self, index: u32) -> Option<&mut Path> {
        self.paths.iter_mut().find(|p| p.index == Some(index))
    }

    fn link(&mut self, index: u32, flags: u32, name: Option<&str>, carrier: bool, out: &mut Vec<RtnlEvent>) {
        // Renamed away: the monitored name has no interface now.
        if let Some(p) = self.by_index(index)
            && name.is_some_and(|n| n != p.name)
        {
            p.detach(out);
        }
        let found = match name {
            Some(n) => self.paths.iter_mut().find(|p| p.name == n),
            None => self.by_index(index),
        };
        let Some(p) = found else { return };
        if p.index != Some(index) {
            p.attach(index, out);
        }
        if std::mem::replace(&mut p.carrier, carrier) != carrier {
            p.push(if carrier { RtnlChange::LinkUp } else { RtnlChange::LinkDown }, None, out);
        }
        // The kernel drops the routes of an interface that goes admin down with no message.
        if flags & IFF_UP == 0 {
            p.drop_routes(None, out);
        }
    }
}

impl Path {
    fn push(&self, change: RtnlChange, family: Option<IpFamily>, out: &mut Vec<RtnlEvent>) {
        out.push(RtnlEvent { family, ..RtnlEvent::new(change, Some(&self.name)) });
    }

    fn forget(&mut self) {
        self.carrier = false;
        self.addrs.clear();
        self.routes.clear();
        self.neighbours.clear();
    }

    fn attach(&mut self, index: u32, out: &mut Vec<RtnlEvent>) {
        self.forget();
        self.index = Some(index);
        self.push(RtnlChange::LinkAdded, None, out);
    }

    fn detach(&mut self, out: &mut Vec<RtnlEvent>) {
        self.forget();
        self.index = None;
        self.push(RtnlChange::LinkRemoved, None, out);
    }

    fn address(&mut self, gone: bool, addr: IpAddr, out: &mut Vec<RtnlEvent>) {
        let family = if addr.is_ipv4() { IpFamily::V4 } else { IpFamily::V6 };
        if !gone {
            if self.addrs.insert(addr) {
                self.push(RtnlChange::SelfAddrAdded, Some(family), out);
            }
        } else if self.addrs.remove(&addr) {
            self.push(RtnlChange::SelfAddrRemoved, Some(family), out);
            // With the last IPv4 address the kernel drops the IPv4 routes with no message.
            if addr.is_ipv4() && !self.addrs.iter().any(IpAddr::is_ipv4) {
                self.drop_routes(Some(IpFamily::V4), out);
            }
        }
    }

    fn route(&mut self, gone: bool, key: (IpFamily, u32), gateway: Option<IpAddr>, out: &mut Vec<RtnlEvent>) {
        if gone {
            if self.routes.remove(&key).is_some() {
                self.push(RtnlChange::DefaultRouteRemoved, Some(key.0), out);
            }
            return;
        }
        if let Some(g) = gateway
            && self.gateways.insert(key.0, g) != Some(g)
        {
            self.neighbours.remove(&key.0);
        }
        if self.routes.insert(key, gateway) != Some(gateway) {
            self.push(RtnlChange::DefaultRouteSet, Some(key.0), out);
        }
    }

    fn drop_routes(&mut self, family: Option<IpFamily>, out: &mut Vec<RtnlEvent>) {
        let gone: Vec<_> = self.routes.keys().copied().filter(|k| family.is_none_or(|f| f == k.0)).collect();
        for key in gone {
            self.route(true, key, None, out);
        }
    }

    fn neighbour(&mut self, addr: IpAddr, state: u16, mac_hash: Option<u64>, out: &mut Vec<RtnlEvent>) {
        let Some(family) = self.gateways.iter().find(|(_, g)| **g == addr).map(|(f, _)| *f) else { return };
        let reachable = if state & NUD_FAILED != 0 {
            false
        } else if state & (NUD_REACHABLE | NUD_STALE | NUD_PERMANENT) != 0 {
            true
        } else {
            return;
        };
        self.set_neighbour(family, reachable, mac_hash, out);
    }

    fn set_neighbour(&mut self, family: IpFamily, reachable: bool, mac_hash: Option<u64>, out: &mut Vec<RtnlEvent>) {
        let before = self.neighbours.get(&family).copied();
        // A `FAILED` entry has no MAC: keep the last one, so a new device is seen after it.
        let now = Neighbour { reachable, mac_hash: mac_hash.or(before.and_then(|b| b.mac_hash)) };
        self.neighbours.insert(family, now);
        if before.is_some_and(|b| b.reachable == now.reachable && b.mac_hash == now.mac_hash) {
            return;
        }
        let change = if reachable { RtnlChange::GatewayReachable } else { RtnlChange::GatewayFailed };
        self.push(change, Some(family), out);
        if let Some(e) = out.last_mut() {
            e.gateway_mac_hash = now.mac_hash.map(|h| format!("{h:016x}"));
        }
    }

    /// Moves to the state `new` of a snapshot, with the live change for each difference: the link,
    /// then the addresses (new ones first, so the last IPv4 address never leaves a gap that drops
    /// the routes), the routes and the gateway neighbour. A neighbour that the snapshot lacks (the
    /// kernel expired it) is unknown, not changed.
    fn become_like(&mut self, new: Path, out: &mut Vec<RtnlEvent>) {
        match (self.index, new.index) {
            (Some(_), None) => self.detach(out),
            (old, Some(index)) if old != Some(index) => self.attach(index, out),
            _ => {}
        }
        if self.carrier != new.carrier {
            self.carrier = new.carrier;
            self.push(if new.carrier { RtnlChange::LinkUp } else { RtnlChange::LinkDown }, None, out);
        }
        for addr in &new.addrs {
            self.address(false, *addr, out);
        }
        let gone: Vec<_> = self.addrs.iter().filter(|a| !new.addrs.contains(a)).copied().collect();
        for addr in gone {
            self.address(true, addr, out);
        }
        let gone: Vec<_> = self.routes.keys().filter(|k| !new.routes.contains_key(k)).copied().collect();
        for key in gone {
            self.route(true, key, None, out);
        }
        for (key, gateway) in &new.routes {
            self.route(false, *key, *gateway, out);
        }
        for (family, n) in &new.neighbours {
            self.set_neighbour(*family, n.reachable, n.mac_hash, out);
        }
    }
}
