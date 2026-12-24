//! The pair of `socket.rs` for a system without netlink: the socket never opens, and the type has
//! no value, so no call can give a result that was not read.

use crate::rtnl_events::Received;
use anyhow::{Result, bail};
use std::convert::Infallible;
use std::time::Duration;

/// A generic netlink socket: Linux only.
#[derive(Debug)]
pub struct GenlSocket(Infallible);

impl GenlSocket {
    pub fn open(_timeout: Duration) -> Result<Self> {
        bail!("cannot open netlink socket: this system has no netlink")
    }

    pub fn open_multicast(_group_id: u32, _timeout: Duration) -> Result<Self> {
        bail!("cannot open netlink socket: this system has no netlink")
    }

    pub fn next_seq(&mut self) -> u32 {
        match self.0 {}
    }

    pub fn recv_datagram(&mut self) -> Result<Received> {
        match self.0 {}
    }

    pub fn request(&mut self, _req: &[u8], _seq: u32) -> Result<Vec<Vec<u8>>> {
        match self.0 {}
    }

    pub fn family_info(&mut self, _name: &str) -> Result<(u16, Vec<(String, u32)>)> {
        match self.0 {}
    }

    pub fn family_id(&mut self, _name: &str) -> Result<u16> {
        match self.0 {}
    }
}
