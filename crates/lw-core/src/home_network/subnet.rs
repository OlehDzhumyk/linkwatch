//! An IPv4 subnet, and whether two of them share addresses.

use std::net::Ipv4Addr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Subnet {
    ip: Ipv4Addr,
    prefix: u8,
}

impl Subnet {
    /// None for a prefix that is no subnet of a LAN: above 32, or 0, which holds every address.
    pub(super) fn of(ip: Ipv4Addr, prefix: u8) -> Option<Self> {
        (1..=32).contains(&prefix).then_some(Self { ip, prefix })
    }

    pub(super) fn has(self, ip: Ipv4Addr) -> bool {
        same_net(self.ip, ip, self.prefix)
    }

    /// Whether the subnet of `ip` shares addresses with this one: two subnets do when they are equal
    /// up to the shorter prefix. A prefix that is not known counts as an overlap.
    pub(super) fn may_overlap(self, ip: Ipv4Addr, prefix: Option<u8>) -> bool {
        prefix.and_then(|p| Self::of(ip, p)).is_none_or(|o| same_net(self.ip, ip, self.prefix.min(o.prefix)))
    }
}

/// `prefix` is 1 to 32 ([`Subnet::of`]).
fn same_net(a: Ipv4Addr, b: Ipv4Addr, prefix: u8) -> bool {
    let mask = u32::MAX << (32 - u32::from(prefix));
    (u32::from(a) ^ u32::from(b)) & mask == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlap_table() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let net = Subnet::of(ip("192.0.2.10"), 24).unwrap();
        for (case, other, prefix, want) in [
            ("the same subnet", "192.0.2.11", Some(24), true),
            ("a part of it", "192.0.2.129", Some(25), true),
            ("one address of it (a VPN)", "192.0.2.77", Some(32), true),
            ("a larger one around it", "192.0.2.77", Some(16), true),
            ("another subnet", "198.51.100.1", Some(24), false),
            ("prefix not known", "198.51.100.1", None, true),
            ("prefix 0 holds every address", "198.51.100.1", Some(0), true),
            ("no valid prefix", "198.51.100.1", Some(33), true),
        ] {
            assert_eq!(net.may_overlap(ip(other), prefix), want, "{case}");
        }
        let half = Subnet::of(ip("192.0.2.10"), 25).unwrap();
        assert!(half.has(ip("192.0.2.127")) && !half.has(ip("192.0.2.128")), "the edge of the subnet");
        assert!(!half.may_overlap(ip("192.0.2.129"), Some(25)), "the subnet beside it");
        assert_eq!((Subnet::of(ip("192.0.2.1"), 0), Subnet::of(ip("192.0.2.1"), 33)), (None, None));
    }
}
