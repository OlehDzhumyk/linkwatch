//! The state of each interface between two checks: which event, if any, a check gives
//! (the state table in `lease.rs`).

use super::find::{Finder, Found, LeaseDirs};
use super::{Facts, host, info};
use crate::model::{DhcpLeaseEvent, EventKind, LeaseField, LeaseHost, LeaseInfo, LeaseNotSeen};
use std::collections::{BTreeSet, HashMap};
use std::net::Ipv4Addr;
use std::time::{Duration, SystemTime};

/// Checks in a row with a cut-off file before it is not just a write in progress. A client writes
/// a lease in well under one check period (10 s), so three checks mean the file stays like this.
const HALF_WRITTEN_CHECKS: u32 = 3;
/// The DHCP value for a lease without an end (RFC 2131: all ones).
const NO_END: u64 = u32::MAX as u64;

/// The interface to check, with what its link says now (for the roles).
#[derive(Debug, Clone, Copy)]
pub struct LeaseIface<'a> {
    pub name: &'a str,
    pub ifindex: Option<u32>,
    pub ipv4: Option<Ipv4Addr>,
    pub gateway: Option<Ipv4Addr>,
}

/// What the files of one interface say at one check.
#[derive(Debug, PartialEq, Eq)]
enum Picked {
    Lease(Box<Facts>),
    /// The newest file is cut off.
    Pending,
    NotSeen(LeaseNotSeen),
}

/// What the last event of an interface said.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Said {
    #[default]
    Nothing,
    Lease,
    NotSeen(LeaseNotSeen),
}

#[derive(Debug, Default)]
struct State {
    said: Said,
    /// The last lease that was seen. It stays while the lease is not seen, for the comparison.
    last: Option<Facts>,
    /// The own address and the server of the last lease that stated a server, together: a lease of
    /// another network must not get this server.
    stated: Option<(Ipv4Addr, Ipv4Addr)>,
    pending: u32,
}

#[derive(Debug)]
pub struct LeaseWatch {
    finder: Finder,
    states: HashMap<String, State>,
}

impl LeaseWatch {
    pub fn new(dirs: LeaseDirs) -> Self {
        Self { finder: Finder::new(dirs), states: HashMap::new() }
    }

    /// Reads the changed lease files of one interface. `now` finds an expired lease.
    pub fn check(&mut self, iface: &LeaseIface<'_>, now: SystemTime) -> Option<EventKind> {
        let picked = pick(self.finder.find(iface.name, iface.ifindex), now);
        self.states.entry(iface.name.to_string()).or_default().step(picked, iface)
    }

    /// The server of the lease that the last check of `iface` saw; `None` is unknown. The lease must
    /// be of the address that the link has now: a file of the network before, or of a time before a
    /// fixed address, says nothing about this network. A lease that states no server keeps the last
    /// stated one only when that one came with the same address. Only for the comparison with the
    /// server before: it may be a LAN address, so do not store or print it.
    pub fn server(&self, iface: &LeaseIface<'_>) -> Option<Ipv4Addr> {
        let state = self.states.get(iface.name).filter(|s| s.said == Said::Lease)?;
        let (address, server) = state.stated?;
        let now = [state.last.as_ref()?.address, iface.ipv4];
        (now == [Some(address); 2]).then_some(server)
    }
}

/// Only a start that the file states can end a lease. The time of the last write is a guess: a
/// client may renew its lease and not write the file again.
fn expired(f: &Facts, now: SystemTime) -> bool {
    let end = f
        .lease_s
        .filter(|s| *s != NO_END)
        .zip(f.start.filter(|_| f.stated_start))
        .and_then(|(len, at)| at.checked_add(Duration::from_secs(len)));
    end.is_some_and(|end| end < now)
}

/// The newest lease that has not ended. A newer cut-off file means: wait, its writer holds the
/// lease now.
fn pick(found: Vec<Found>, now: SystemTime) -> Picked {
    let mut best: Option<(SystemTime, Box<Facts>)> = None;
    let (mut cut, mut ended, mut denied) = (None, false, false);
    for file in found {
        match file {
            Found::Lease { facts, .. } if expired(&facts, now) => ended = true,
            Found::Lease { facts, written } if best.as_ref().is_none_or(|(at, _)| written > *at) => best = Some((written, facts)),
            Found::Lease { .. } => {}
            Found::Incomplete { written } => cut = cut.max(Some(written)),
            Found::Denied => denied = true,
        }
    }
    match best {
        Some((at, facts)) if cut.is_none_or(|c| c <= at) => Picked::Lease(facts),
        _ if cut.is_some() => Picked::Pending,
        _ if ended => Picked::NotSeen(LeaseNotSeen::Expired),
        _ if denied => Picked::NotSeen(LeaseNotSeen::NoPermission),
        _ => Picked::NotSeen(LeaseNotSeen::NoFile),
    }
}

impl State {
    fn step(&mut self, picked: Picked, iface: &LeaseIface<'_>) -> Option<EventKind> {
        match picked {
            Picked::Pending => {
                self.pending = self.pending.saturating_add(1);
                (self.pending >= HALF_WRITTEN_CHECKS).then(|| self.lost(LeaseNotSeen::Unreadable, iface)).flatten()
            }
            Picked::NotSeen(why) => {
                self.pending = 0;
                self.lost(why, iface)
            }
            Picked::Lease(facts) => {
                self.pending = 0;
                self.seen(*facts, iface)
            }
        }
    }

    fn lost(&mut self, why: LeaseNotSeen, iface: &LeaseIface<'_>) -> Option<EventKind> {
        if self.said == Said::NotSeen(why) {
            return None;
        }
        self.said = Said::NotSeen(why);
        Some(event(iface, None, Vec::new(), None, Some(why)))
    }

    fn seen(&mut self, new: Facts, iface: &LeaseIface<'_>) -> Option<EventKind> {
        let changed = self.last.as_ref().map(|old| differences(old, &new)).unwrap_or_default();
        let prev_server =
            self.last.as_ref().filter(|_| changed.contains(&LeaseField::Server)).and_then(|old| old.server.map(|a| host(a, old, iface)));
        let report = self.said != Said::Lease || !changed.is_empty();
        let lease = report.then(|| info(&new, iface));
        self.said = Said::Lease;
        if new.server.is_some() {
            self.stated = new.address.zip(new.server);
        }
        self.last = Some(remember(self.last.take(), new));
        lease.map(|lease| event(iface, Some(lease), changed, prev_server, None))
    }
}

fn event(
    iface: &LeaseIface<'_>,
    lease: Option<LeaseInfo>,
    changed: Vec<LeaseField>,
    prev_server: Option<LeaseHost>,
    not_seen: Option<LeaseNotSeen>,
) -> EventKind {
    EventKind::DhcpLease(DhcpLeaseEvent { iface: iface.name.to_string(), lease, changed, prev_server, not_seen })
}

/// What differs. A value that one side does not state is unknown, so it is no difference.
fn differences(old: &Facts, new: &Facts) -> Vec<LeaseField> {
    let differ = |a: Option<Ipv4Addr>, b: Option<Ipv4Addr>| a.zip(b).is_some_and(|(a, b)| a != b);
    // A server may give its DNS list in another order each time.
    let set = |f: &Facts| f.dns.iter().copied().collect::<BTreeSet<_>>();
    let mut out = Vec::new();
    if differ(old.server, new.server) {
        out.push(LeaseField::Server);
    }
    if differ(old.address, new.address) {
        out.push(LeaseField::Address);
    }
    if !old.dns.is_empty() && !new.dns.is_empty() && set(old) != set(new) {
        out.push(LeaseField::Dns);
    }
    out
}

/// The new lease, with the old values where the new one states none.
fn remember(old: Option<Facts>, mut new: Facts) -> Facts {
    let Some(old) = old else { return new };
    new.server = new.server.or(old.server);
    new.address = new.address.or(old.address);
    new.router = new.router.or(old.router);
    if new.dns.is_empty() {
        new.dns = old.dns;
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LeaseSource;

    #[test]
    fn the_server_is_known_only_while_a_lease_of_the_address_is_seen() {
        let ip = |n| Some(Ipv4Addr::new(192, 0, 2, n));
        let (own, a, b) = (ip(50), ip(1), ip(9));
        let link = |name, ipv4| LeaseIface { name, ifindex: None, ipv4, gateway: None };
        let of = |source, address, server| Picked::Lease(Box::new(Facts { address, server, ..Facts::empty(source) }));
        let lease = |address, server| of(LeaseSource::NetworkManager, address, server);
        let mut watch = LeaseWatch::new(LeaseDirs::under(std::path::Path::new("/nonexistent")));
        assert_eq!(watch.server(&link("wlo1", own)), None, "no check yet");
        let rows = [
            ("a lease that states no address", lease(None, a), None),
            ("the start after a move: the old lease", lease(ip(51), a), None),
            ("the start after a move: a lease that states no server", lease(own, None), None),
            ("a lease", lease(own, a), a),
            ("the same server from another client", of(LeaseSource::Networkd, own, a), a),
            ("a new server", lease(own, b), b),
            ("a lease that states no server: the last one", lease(own, None), b),
            ("a write in progress", Picked::Pending, b),
            ("no lease seen", Picked::NotSeen(LeaseNotSeen::Expired), None),
            ("a lease of another address", lease(ip(51), a), None),
            ("seen again", lease(own, a), a),
            ("one read of another network", lease(ip(51), b), None),
            ("back, a lease that states no server: not the one of the other network", lease(own, None), None),
            ("a server of a lease that states no address", lease(None, b), None),
        ];
        for (case, picked, want) in rows {
            watch.states.entry("wlo1".into()).or_default().step(picked, &link("wlo1", own));
            let got = [link("wlo1", own), link("wlo1", None), link("eth0", own)].map(|l| watch.server(&l));
            assert_eq!(got, [want, None, None], "{case}");
        }
    }

    #[test]
    fn why_no_lease_is_seen() {
        let at = |s| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        let file = |written, lease_s| {
            let facts = Facts { start: Some(at(0)), stated_start: true, lease_s, ..Facts::empty(LeaseSource::Dhclient) };
            Found::Lease { facts: Box::new(facts), written: at(written) }
        };
        let why = |found: Vec<Found>| match pick(found, at(100)) {
            Picked::NotSeen(why) => Some(why),
            _ => None,
        };
        assert_eq!(why(vec![]), Some(LeaseNotSeen::NoFile));
        assert_eq!(why(vec![Found::Denied]), Some(LeaseNotSeen::NoPermission), "unknown, not no lease");
        assert_eq!(why(vec![file(1, Some(99)), Found::Denied]), Some(LeaseNotSeen::Expired));
        assert_eq!(why(vec![file(1, Some(100))]), None);
        assert_eq!(why(vec![file(1, Some(NO_END))]), None);
        assert_eq!(why(vec![file(1, None), Found::Denied]), None);
        // A cut-off file that is older than a lease does not hide it; a newer one does.
        assert!(matches!(pick(vec![file(5, None), Found::Incomplete { written: at(4) }], at(100)), Picked::Lease(_)));
        assert_eq!(pick(vec![file(5, None), Found::Incomplete { written: at(6) }], at(100)), Picked::Pending);
    }
}
