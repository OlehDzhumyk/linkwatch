//! Every IPv4 address of this host with its interface: virtual interfaces and USB tethers too, which
//! `link::list_candidates` leaves out (task 0570). Home mode needs all of them: a peer with an own address
//! is a program on this host, and an unknown interface in the home subnet is a way in.

use crate::model::OwnAddr;
use std::net::Ipv4Addr;

// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "own_addrs/sys_other.rs"]
mod sys;

/// One address as the system gives it: interface name, address, netmask.
type Raw = (String, Ipv4Addr, Option<Ipv4Addr>);

/// The addresses now. None: not known.
#[must_use]
pub fn read() -> Option<Vec<OwnAddr>> {
    Some(sys::addresses()?.into_iter().map(own_addr).collect())
}

/// `getifaddrs` gives the label of an address as its interface name: `eth0:1` is an address of
/// `eth0`. A kernel interface name has no colon.
fn own_addr((name, ip, mask): Raw) -> OwnAddr {
    let iface = name.split(':').next().unwrap_or_default().to_string();
    OwnAddr { iface, ip, prefix: mask.and_then(prefix_of) }
}

/// The prefix length of a netmask. None for a mask with a gap.
fn prefix_of(mask: Ipv4Addr) -> Option<u8> {
    let bits = u32::from(mask);
    let ones = bits.leading_ones();
    (ones == bits.count_ones()).then_some(ones as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_has_its_interface_and_prefix() {
        let ip = Ipv4Addr::new(192, 0, 2, 10);
        let mask = |a, b, c, d| Some(Ipv4Addr::new(a, b, c, d));
        for (case, name, mask, iface, prefix) in [
            ("a LAN", "eth0", mask(255, 255, 255, 0), "eth0", Some(24)),
            ("one address, a VPN", "wg0", mask(255, 255, 255, 255), "wg0", Some(32)),
            ("an address with a label", "eth0:1", mask(255, 255, 255, 128), "eth0", Some(25)),
            ("no netmask", "ppp0", None, "ppp0", None),
            ("a mask with a gap", "eth0", mask(255, 0, 255, 0), "eth0", None),
        ] {
            assert_eq!(own_addr((name.into(), ip, mask)), OwnAddr { iface: iface.into(), ip, prefix }, "{case}");
        }
    }

    /// Loopback is an interface that is never measured, so the list comes from the system, not from
    /// the interfaces to measure.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_list_has_the_loopback_address() {
        let list = read().unwrap();
        let lo = OwnAddr { iface: "lo".into(), ip: Ipv4Addr::LOCALHOST, prefix: Some(8) };
        assert!(list.contains(&lo), "{} addresses", list.len());
    }
}
