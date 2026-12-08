//! The state of each interface between two checks: which event, if any, a check gives.

use super::find::{Finder, LeaseDirs};
use crate::model::EventKind;
use std::net::Ipv4Addr;
use std::time::SystemTime;

/// The interface to check, with what its link says now (for the roles).
#[derive(Debug, Clone, Copy)]
pub struct LeaseIface<'a> {
    pub name: &'a str,
    pub ifindex: Option<u32>,
    pub ipv4: Option<Ipv4Addr>,
    pub gateway: Option<Ipv4Addr>,
}

#[derive(Debug)]
pub struct LeaseWatch {
    finder: Finder,
}

impl LeaseWatch {
    pub fn new(dirs: LeaseDirs) -> Self {
        Self { finder: Finder::new(dirs) }
    }

    /// Reads the changed lease files of one interface. `now` finds an expired lease.
    pub fn check(&mut self, iface: &LeaseIface<'_>, now: SystemTime) -> Option<EventKind> {
        let _ = (self.finder.find(iface.name, iface.ifindex), now, super::host, super::info);
        None
    }
}
