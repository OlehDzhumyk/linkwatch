//! IPv4 address helpers.

use std::net::{IpAddr, Ipv4Addr};

/// The IPv4 address of `ip`, `None` for IPv6. For the boundary to code and stored fields that
/// hold IPv4 only (ADR 0012 rule 2).
pub fn as_v4(ip: IpAddr) -> Option<Ipv4Addr> {
    match ip {
        IpAddr::V4(a) => Some(a),
        IpAddr::V6(_) => None,
    }
}

/// Canonical CIDR string for `ip/prefix`, e.g. `"192.0.2.0/24"`.
pub fn subnet_cidr(ip: Ipv4Addr, prefix: u8) -> String {
    let p = prefix.min(32);
    let mask = if p == 0 { 0 } else { u32::MAX << (32 - u32::from(p)) };
    let net = Ipv4Addr::from(u32::from(ip) & mask);
    format!("{net}/{p}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cidr_of_address_and_prefix() {
        assert_eq!(subnet_cidr(Ipv4Addr::new(192, 0, 2, 118), 24), "192.0.2.0/24");
        assert_eq!(subnet_cidr(Ipv4Addr::new(10, 20, 30, 40), 0), "0.0.0.0/0");
    }
}
