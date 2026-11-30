//! IPv4 address helpers.

use std::net::Ipv4Addr;

/// Canonical CIDR string for `ip/prefix`, e.g. `"192.168.0.0/24"`.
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
        assert_eq!(subnet_cidr(Ipv4Addr::new(192, 168, 0, 118), 24), "192.168.0.0/24");
        assert_eq!(subnet_cidr(Ipv4Addr::new(10, 20, 30, 40), 0), "0.0.0.0/0");
    }
}
