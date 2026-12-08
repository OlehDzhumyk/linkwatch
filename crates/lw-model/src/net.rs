//! IP address helpers.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The IPv4 address of `ip`, `None` for IPv6. For the boundary to code and stored fields that
/// hold IPv4 only (ADR 0012 rule 2).
pub fn as_v4(ip: IpAddr) -> Option<Ipv4Addr> {
    match ip {
        IpAddr::V4(a) => Some(a),
        IpAddr::V6(_) => None,
    }
}

/// Canonical CIDR string for `ip/prefix`, e.g. `"192.0.2.0/24"`. A prefix longer than the
/// address is cut to the address length.
pub fn subnet_cidr(ip: IpAddr, prefix: u8) -> String {
    let (net, p): (IpAddr, u8) = match ip {
        IpAddr::V4(a) => {
            let p = prefix.min(32);
            let mask = u32::MAX.checked_shl(32 - u32::from(p)).unwrap_or(0);
            (Ipv4Addr::from(u32::from(a) & mask).into(), p)
        }
        IpAddr::V6(a) => {
            let p = prefix.min(128);
            let mask = u128::MAX.checked_shl(128 - u32::from(p)).unwrap_or(0);
            (Ipv6Addr::from(u128::from(a) & mask).into(), p)
        }
    };
    format!("{net}/{p}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cidr_of_address_and_prefix() {
        assert_eq!(subnet_cidr(Ipv4Addr::new(192, 0, 2, 118).into(), 24), "192.0.2.0/24");
        assert_eq!(subnet_cidr(Ipv4Addr::new(10, 20, 30, 40).into(), 0), "0.0.0.0/0");
        let v6 = Ipv6Addr::new(0x2001, 0xdb8, 0, 1, 0, 0, 0, 5).into();
        assert_eq!(subnet_cidr(v6, 64), "2001:db8:0:1::/64");
        assert_eq!(subnet_cidr(v6, 0), "::/0");
    }
}
