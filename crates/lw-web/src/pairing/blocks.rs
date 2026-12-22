//! The addresses that get no new code after a "Reject" (task 0568; ADR 0016, "The block of an
//! address"). In memory only, pure: the caller gives the clock.

use crate::limits::{PAIR_BLOCK_S, PAIR_BLOCKS_MAX};
use std::net::IpAddr;
use std::time::Duration;

/// One entry per whole address, IPv4-mapped as IPv4: an IPv6 address does not count by its /64, or
/// one client could block every other one of the LAN.
#[derive(Default)]
pub(super) struct Blocks(Vec<(IpAddr, Duration)>);

impl Blocks {
    /// Blocks `ip` from `now` on. A full list drops the block that ends first: a reject always works.
    pub(super) fn add(&mut self, ip: IpAddr, now: Duration) {
        let ip = ip.to_canonical();
        self.0.retain(|(i, end)| *i != ip && now < *end);
        // The ends are in the order of the list: every block has the same length.
        if self.0.len() >= PAIR_BLOCKS_MAX {
            self.0.remove(0);
        }
        self.0.push((ip, now + Duration::from_secs(PAIR_BLOCK_S)));
    }

    pub(super) fn holds(&self, ip: IpAddr, now: Duration) -> bool {
        let ip = ip.to_canonical();
        self.0.iter().any(|(i, end)| *i == ip && now < *end)
    }
}
