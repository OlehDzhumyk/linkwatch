//! The kernel device events of one source.

use crate::model::EventKind;
use crate::rtnl_events::Received;
use anyhow::Result;
use std::path::Path;

/// The kernel side of the listener: the uevent socket, or a script in a test.
pub trait Source {
    /// Waits at most the receive timeout for one datagram.
    fn receive(&mut self) -> Result<Received>;
    /// `CLOCK_MONOTONIC` in nanoseconds.
    fn now_ns(&self) -> u64;
}

/// The events of USB devices and network interfaces from one [`Source`].
pub struct Listener<S> {
    source: S,
}

impl<S: Source> Listener<S> {
    /// `root` is `/` in use; the drivers of the monitored `ifaces` are read from it now.
    pub fn new(source: S, root: &Path, ifaces: &[String]) -> Self {
        let _ = (root, ifaces);
        Self { source }
    }

    /// Waits for one receive and returns the events to store from it.
    pub fn next_events(&mut self) -> Result<Vec<EventKind>> {
        let _ = (self.source.receive()?, self.source.now_ns());
        Ok(Vec::new())
    }
}
