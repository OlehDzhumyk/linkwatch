//! The refusals of an echo (task 0668): which ICMP errors end the probe, and which role the sender has. Linux.
//!
//! Without `IP_RECVERR` the kernel gives a connected ping socket only the errors that it calls hard, as an error of
//! `recv`, and drops the others: "network unreachable", "host unreachable", "time exceeded". With the option each error
//! is in the error queue and is an error of `recv` too. [`Seen`] gives the probe the result that it has without the
//! option: a hard error ends it, and after another one it waits on. The table is that of the kernel (6.12):
//! `ping_err` and `icmp_err_convert` for IPv4, `icmpv6_err_convert` for IPv6.

use crate::model::{Ipv4Scope, RefusedBy};
use crate::probe::late::Hops;
use std::io;
use std::net::{IpAddr, Ipv6Addr};
use std::time::SystemTime;

/// Entries read from the error queue at one time, and reads of the socket after errors that the probe passes over. One
/// or two are usual: the send stamp and a refusal. The bound keeps a flood of errors from holding the task.
const MAX_READS: usize = 16;

/// An ICMP error for our echo, from the error queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::probe) struct IcmpError {
    /// ICMPv6, not ICMP.
    pub v6: bool,
    pub icmp_type: u8,
    pub code: u8,
    /// The error number that the kernel gives `recv` for it.
    pub errno: i32,
    /// The address of the sender. It stays in the memory of the probe: only its role is stored.
    pub from: Option<IpAddr>,
}

/// What an ICMP error does to the probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::probe) enum Weight {
    /// A refusal that ends the probe with its error number.
    Ends,
    /// A refusal that the probe passes over: it waits for the answer until its time limit.
    Waits,
    /// Not a refusal (source quench, redirect, a type of the future): passed over.
    Nothing,
}

impl IcmpError {
    pub(in crate::probe) fn weight(&self) -> Weight {
        if self.v6 { self.weight6() } else { self.weight4() }
    }

    fn weight4(&self) -> Weight {
        match (self.icmp_type, self.code) {
            // Network or host unreachable, source route failed, two causes of "type of service".
            (3, 0 | 1 | 5 | 11 | 12) => Weight::Waits,
            // Protocol, port, "too big", unknown or isolated, prohibited, precedence.
            (3, _) => Weight::Ends,
            (11, _) => Weight::Waits, // time exceeded
            (12, _) => Weight::Ends,  // parameter problem
            (_, _) => Weight::Nothing,
        }
    }

    fn weight6(&self) -> Weight {
        match (self.icmp_type, self.code) {
            // No route, beyond the scope of the source address, address unreachable.
            (1, 0 | 2 | 3) => Weight::Waits,
            (1, _) => Weight::Ends,      // prohibited, port, policy, reject route
            (2 | 3, _) => Weight::Waits, // too big, time exceeded
            (4, _) => Weight::Ends,      // parameter problem
            (_, _) => Weight::Nothing,
        }
    }
}

/// The role of the sender `from`; `own`: the source address of the echo.
pub(in crate::probe) fn role(from: Option<IpAddr>, own: Option<IpAddr>, hops: &Hops) -> RefusedBy {
    let Some(from) = from else { return RefusedBy::Other };
    if from.is_loopback() || own == Some(from) {
        RefusedBy::Own
    } else if hops.gateway == Some(from) {
        RefusedBy::Gateway
    } else if hops.isp_hop == Some(from) {
        RefusedBy::IspHop
    } else {
        match from {
            IpAddr::V4(a) => role_of_scope(Ipv4Scope::of(a)),
            IpAddr::V6(a) => role_of_v6(a),
        }
    }
}

fn role_of_scope(scope: Ipv4Scope) -> RefusedBy {
    match scope {
        Ipv4Scope::Loopback => RefusedBy::Own,
        // `IetfProtocol`: the two ends of a provider tunnel (DS-Lite) are 192.0.0.1 and 192.0.0.2.
        Ipv4Scope::Private | Ipv4Scope::Shared | Ipv4Scope::LinkLocal | Ipv4Scope::IetfProtocol => RefusedBy::Private,
        Ipv4Scope::Global => RefusedBy::Public,
        Ipv4Scope::ThisNetwork
        | Ipv4Scope::Documentation
        | Ipv4Scope::Benchmarking
        | Ipv4Scope::Multicast
        | Ipv4Scope::Broadcast
        | Ipv4Scope::Reserved => RefusedBy::Other,
    }
}

fn role_of_v6(a: Ipv6Addr) -> RefusedBy {
    if a.is_unspecified() || a.is_multicast() {
        RefusedBy::Other
    } else if a.is_unique_local() || a.is_unicast_link_local() {
        RefusedBy::Private
    } else {
        RefusedBy::Public
    }
}

/// One entry of the error queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::probe) enum Entry {
    /// The send stamp of the echo ([`crate::probe::stamp`]).
    Sent(SystemTime),
    Icmp(IcmpError),
    /// Another stamp, or an error of this host without a message.
    Else,
}

/// The two queues of an echo socket. A test gives a list.
pub(in crate::probe) trait Queues {
    /// The next entry of the error queue; `None`: it is empty.
    fn entry(&mut self) -> Option<Entry>;
    /// The next packet into `buf`, or the pending error of the socket.
    fn packet(&mut self, buf: &mut [u8]) -> io::Result<Packet>;
}

/// A packet of the socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::probe) struct Packet {
    pub len: usize,
    /// The reply stamp of the kernel.
    pub stamp: Option<SystemTime>,
    /// The TTL, or the hop limit of IPv6.
    pub ttl: Option<u8>,
}

/// What the error queue of one echo said so far.
#[derive(Debug, Default)]
pub(in crate::probe) struct Seen {
    pub sent: Option<SystemTime>,
    /// The refusal of the echo: the one that ended it, else the first one.
    pub refusal: Option<IcmpError>,
    /// The error numbers of the refusals that the probe passed over. The kernel gives each of them to `recv` too, some
    /// time after the entry of the queue.
    passed: Vec<i32>,
}

impl Seen {
    /// Reads the error queue. Returns a refusal that ends the probe; the entries after it stay in the queue.
    pub(in crate::probe) fn drain(&mut self, q: &mut impl Queues) -> Option<IcmpError> {
        for _ in 0..MAX_READS {
            let e = match q.entry()? {
                Entry::Icmp(e) => e,
                Entry::Sent(at) => {
                    self.sent = self.sent.or(Some(at));
                    continue;
                }
                Entry::Else => continue,
            };
            let weight = e.weight();
            if weight != Weight::Nothing {
                self.refusal = self.refusal.or(Some(e));
            }
            if weight == Weight::Ends {
                return Some(e);
            }
            self.passed.push(e.errno);
        }
        None
    }

    /// The next packet, with the errors that a socket without the error queue gives, and no other one.
    pub(in crate::probe) fn next(&mut self, q: &mut impl Queues, buf: &mut [u8]) -> io::Result<Packet> {
        for _ in 0..MAX_READS {
            // The queue first: it says what the pending error of the socket is.
            if let Some(end) = self.drain(q) {
                return Err(self.end_with(end));
            }
            let err = match q.packet(buf) {
                Ok(p) => return Ok(p),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Err(e),
                Err(e) => e,
            };
            // An error between the two reads: its entry is in the queue now.
            if let Some(end) = self.drain(q) {
                return Err(self.end_with(end));
            }
            if !err.raw_os_error().is_some_and(|n| self.passed.contains(&n)) {
                return Err(err);
            }
        }
        Err(io::ErrorKind::WouldBlock.into())
    }

    /// Reads what is left in the error queue after the result: the send stamp, and a refusal that came last.
    pub(in crate::probe) fn rest(&mut self, q: &mut impl Queues) {
        for _ in 0..MAX_READS {
            if self.drain(q).is_none() {
                return;
            }
        }
    }

    fn end_with(&mut self, end: IcmpError) -> io::Error {
        self.refusal = Some(end);
        io::Error::from_raw_os_error(end.errno)
    }
}

#[cfg(test)]
#[path = "refusal_tests.rs"]
mod tests;
