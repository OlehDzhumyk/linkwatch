//! The pair of `socket.rs` for a system without netlink: the socket never opens, and the type has
//! no value, so no call can give a result that was not read.

use super::Source;
use crate::rtnl_events::Received;
use anyhow::{Result, bail};
use std::convert::Infallible;

/// The rtnetlink socket: Linux only.
pub struct Socket(Infallible);

impl Socket {
    pub(super) fn open() -> Result<Self> {
        bail!("cannot open rtnetlink socket: this system has no netlink")
    }
}

impl Source for Socket {
    fn receive(&mut self) -> Result<Received> {
        match self.0 {}
    }

    fn snapshot(&mut self) -> Result<Vec<Vec<u8>>> {
        match self.0 {}
    }

    fn now_ns(&self) -> u64 {
        match self.0 {}
    }
}
