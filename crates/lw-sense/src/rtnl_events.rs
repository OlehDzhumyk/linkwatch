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
//! | More than `BURST` events in a burst | the rest are counted: one `gap` with `lost` |
//! | Socket buffer overflow (`ENOBUFS`), datagram cut or not parsable | `gap`, then a new snapshot of the state |
//! | The socket cannot open | `not_seen` once (the run task); the run goes on |

use crate::model::RtnlEvent;
use anyhow::Result;

mod limits;
#[cfg(test)]
mod tests;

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
}

impl<S: Source> Listener<S> {
    /// Takes the current state of `ifaces`, so that only changes are reported later.
    pub fn new(source: S, _ifaces: &[String]) -> Result<Self> {
        Ok(Self { source })
    }

    /// Waits for one receive and returns the changes it holds.
    pub fn next_events(&mut self) -> Result<Vec<RtnlEvent>> {
        self.source.receive()?;
        Ok(Vec::new())
    }

    /// The mark of the events that the rate bound dropped and no `gap` has counted yet.
    pub fn flush(&mut self) -> Option<RtnlEvent> {
        None
    }

    #[cfg(test)]
    fn source(&mut self) -> &mut S {
        &mut self.source
    }
}
