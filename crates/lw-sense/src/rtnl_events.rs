//! Link, address, default-route and gateway-neighbour changes from the rtnetlink multicast groups,
//! at the time the kernel reports them (task 0421). The 1 s sysfs read cannot see a shorter loss.
//! Reading the groups needs no permission. No call waits longer than a timeout: use a blocking
//! thread.
//!
//! | Case | Result |
//! |---|---|
//! | Carrier of a monitored interface changes | `link_down` / `link_up` at the read time |
//! | A repeat of the known state (lease renewal, wireless event, `STALE` neighbour) | nothing |
//! | A message of an interface that is not monitored | dropped |
//! | A neighbour that is not the gateway; a route that is not a default route in the main table | dropped |
//! | IPv6 link-local address; bridge port message | dropped |
//! | Monitored interface deleted, or renamed to another name | `link_removed` |
//! | A new kernel index has the monitored name | `link_added`, then its changes |
//! | Admin down, or the last IPv4 address removed (the kernel drops routes with no message) | `default_route_removed` |
//! | More events than the rate bound (`limits::BURST`, then one each `REFILL_NS`) | the rest are counted in a `gap` with `lost` |
//! | Socket buffer overflow (`ENOBUFS`), datagram cut or not parsable | `gap`, then a new snapshot; each difference to the state before is a change (a link that went down and stays down gives `link_down`; one that came back gives nothing) |
//! | The socket cannot open | `not_seen` once (the run task); the run goes on |

use crate::budget::{Bound, Budget};
use crate::model::{RtnlChange, RtnlEvent};
use anyhow::Result;
use tracker::Tracker;

#[cfg_attr(not(target_os = "linux"), expect(dead_code, reason = "some constants are only for the Linux socket"))]
mod limits;
#[cfg_attr(not(target_os = "linux"), expect(dead_code, reason = "some constants are only for the Linux socket"))]
mod parse;
#[cfg(test)]
pub(crate) mod rate_tests;
#[cfg(target_os = "linux")]
mod socket;
#[cfg(not(target_os = "linux"))]
#[path = "rtnl_events/socket_other.rs"]
mod socket;
#[cfg(test)]
mod tests;
mod tracker;

pub use socket::Socket;
#[cfg(target_os = "linux")]
pub(crate) use socket::bound;

/// The bound of all changes of one listener.
const BOUND: Bound = Bound { burst: limits::BURST, refill_ns: limits::REFILL_NS, report_ns: limits::GAP_REPORT_NS };

/// What one receive gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    Datagram(Vec<u8>),
    /// Nothing arrived before the receive timeout.
    Idle,
    /// The kernel dropped messages, or a datagram did not fit the buffer.
    Overrun,
}

/// The kernel side of the listener: the multicast socket, or a script in a test.
pub trait Source {
    /// Waits at most the receive timeout for one datagram.
    fn receive(&mut self) -> Result<Received>;
    /// The current links, addresses, routes and neighbours, as dump reply datagrams.
    fn snapshot(&mut self) -> Result<Vec<Vec<u8>>>;
    /// `CLOCK_MONOTONIC` in nanoseconds.
    fn now_ns(&self) -> u64;
}

/// The changes of the monitored interfaces, from one [`Source`].
pub struct Listener<S> {
    source: S,
    tracker: Tracker,
    budget: Budget,
    /// Messages were lost: take a new snapshot when the socket is idle, after the queued ones.
    stale: bool,
}

/// A listener on the kernel's rtnetlink groups for `ifaces`.
pub fn open(ifaces: &[String]) -> Result<Listener<Socket>> {
    Listener::new(Socket::open()?, ifaces)
}

/// The mark of `lost` events over the rate bound.
fn over_bound(lost: u64) -> RtnlEvent {
    RtnlEvent { lost: Some(lost), ..RtnlEvent::new(RtnlChange::Gap, None) }
}

fn facts(datagrams: &[Vec<u8>]) -> Result<Vec<parse::Kernel>> {
    let mut out = Vec::new();
    for d in datagrams {
        out.extend(parse::datagram(d)?);
    }
    Ok(out)
}

impl<S: Source> Listener<S> {
    /// Takes the current state of `ifaces`, so that only changes are reported later.
    pub fn new(source: S, ifaces: &[String]) -> Result<Self> {
        let mut this = Self { source, tracker: Tracker::new(ifaces), budget: Budget::new(BOUND), stale: false };
        // The first state is not a change.
        this.resnapshot()?;
        Ok(this)
    }

    /// Takes a new snapshot; returns what differs from the state before.
    fn resnapshot(&mut self) -> Result<Vec<RtnlEvent>> {
        let datagrams = self.source.snapshot()?;
        let changes = self.tracker.reset(facts(&datagrams)?);
        self.stale = false;
        Ok(changes)
    }

    /// Waits for one receive and returns the changes it holds, within the rate bound.
    pub fn next_events(&mut self) -> Result<Vec<RtnlEvent>> {
        let mut found = Vec::new();
        match self.source.receive()? {
            Received::Datagram(d) => match parse::datagram(&d) {
                Ok(facts) => facts.into_iter().for_each(|f| self.tracker.apply(f, &mut found)),
                Err(_) => self.lost(&mut found),
            },
            Received::Overrun => self.lost(&mut found),
            Received::Idle if self.stale => found = self.resnapshot()?,
            Received::Idle => {}
        }
        let now = self.source.now_ns();
        let mut out: Vec<RtnlEvent> = self.budget.due(now).map(over_bound).into_iter().collect();
        out.extend(found.into_iter().filter(|_| self.budget.admit(now)));
        Ok(out)
    }

    fn lost(&mut self, found: &mut Vec<RtnlEvent>) {
        self.stale = true;
        found.push(RtnlEvent::new(RtnlChange::Gap, None));
    }

    /// The mark of the events that the rate bound dropped and no `gap` has counted yet.
    pub fn flush(&mut self) -> Option<RtnlEvent> {
        self.budget.flush().map(over_bound)
    }

    #[cfg(test)]
    fn source(&mut self) -> &mut S {
        &mut self.source
    }
}
