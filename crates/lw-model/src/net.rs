//! IP and MAC address helpers.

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

/// The constant that macOS gives a normal program in place of the router MAC
/// (docs/design/platform-maximum.md §6, trap 1).
const HIDDEN_MAC: [u8; 6] = [0x02, 0, 0, 0, 0, 0];

/// Whether a MAC names one device, such as a router: the only place of this rule (task 0648). All zeros
/// (an incomplete ARP entry), a group address (multicast and broadcast) and [`HIDDEN_MAC`] name none. A
/// locally administered MAC is a real one: a mesh and a phone have it.
pub fn names_device(mac: [u8; 6]) -> bool {
    !is_group(mac) && mac != [0; 6] && mac != HIDDEN_MAC
}

/// Multicast and broadcast: the lowest bit of the first octet.
fn is_group(mac: [u8; 6]) -> bool {
    mac[0] & 1 == 1
}

/// The MAC of a router or of an access point as 6 octets, `:` or `-` between them. A MAC that names no
/// device ([`names_device`]) and any other text are missing: `None` is never "the same" and never
/// "another one".
pub fn mac_octets(text: &str) -> Option<[u8; 6]> {
    parse_mac(text).filter(|m| names_device(*m))
}

/// The group MAC (multicast or broadcast) in `text`. It names no device, so [`mac_octets`] has no answer
/// for it. A gateway that gives one in ARP is a fact of its own (task 0700).
pub fn group_mac(text: &str) -> Option<[u8; 6]> {
    parse_mac(text).filter(|m| is_group(*m))
}

/// 6 octets of 2 hex digits, `:` or `-` between them. No rule on what the MAC names.
fn parse_mac(text: &str) -> Option<[u8; 6]> {
    let mut octets = [0u8; 6];
    let mut parts = text.trim().split([':', '-']);
    for o in &mut octets {
        let p = parts.next()?;
        // Two hex digits only: `from_str_radix` alone also takes a leading `+` (review 0442 r2 f4).
        if p.len() != 2 || !p.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *o = u8::from_str_radix(p, 16).ok()?;
    }
    parts.next().is_none().then_some(octets)
}

/// The one text form of a MAC: lower case, with `:`.
pub fn mac_text(mac: [u8; 6]) -> String {
    mac.map(|b| format!("{b:02x}")).join(":")
}

/// `text` when it names a device: the MAC that a reader may store or show.
pub fn known_mac(text: Option<String>) -> Option<String> {
    text.filter(|m| mac_octets(m).is_some())
}

/// Fills `slot` with `now` when only `now` names a device. True when it was filled.
pub fn fill_mac(slot: &mut Option<String>, now: Option<&str>) -> bool {
    let missing = |m: Option<&str>| m.and_then(mac_octets).is_none();
    let fills = missing(slot.as_deref()) && !missing(now);
    if fills {
        *slot = now.map(Into::into);
    }
    fills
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

    #[test]
    fn a_mac_has_six_octets_and_is_no_placeholder() {
        let want = Some([2, 0, 0, 0, 0, 0x0a]);
        for (text, want) in [
            ("02:00:00:00:00:0a", want),
            ("02-00-00-00-00-0A", want),
            ("00:00:00:00:00:00", None),
            ("ff:ff:ff:ff:ff:ff", None),
            // The placeholder of macOS for a program without the right to see the MAC (task 0648).
            ("02:00:00:00:00:00", None),
            ("02-00-00-00-00-00", None),
            (" 02:00:00:00:00:00 ", None),
            ("01:00:5e:00:00:01", None),
            ("33:33:00:00:00:01", None),
            ("   ", None),
            (" 02:00:00:00:00:0a ", want),
            // A real locally administered MAC (a mesh, a phone) and a global one.
            ("02:11:22:33:44:55", Some([2, 0x11, 0x22, 0x33, 0x44, 0x55])),
            ("00:00:5E:00:53:01", Some([0, 0, 0x5e, 0, 0x53, 1])),
            ("02:00:00:00:00", None),
            ("02:00:00:00:00:0a:01", None),
            ("02:00:00:00:00:+a", None),
            ("", None),
        ] {
            assert_eq!(mac_octets(text), want, "{text}");
        }
    }

    /// Task 0700: a group MAC has its own answer, and it never names a device.
    #[test]
    fn a_group_mac_is_multicast_or_broadcast() {
        for (text, want) in [
            ("01:00:5e:00:00:01", Some([1, 0, 0x5e, 0, 0, 1])),
            ("03-BF-00-00-00-01", Some([3, 0xbf, 0, 0, 0, 1])),
            ("ff:ff:ff:ff:ff:ff", Some([0xff; 6])),
            ("00:00:00:00:00:00", None),
            ("02:00:00:00:00:00", None),
            ("02:00:00:00:00:0a", None),
            ("01:00:5e:00:00", None),
            ("", None),
        ] {
            assert_eq!(group_mac(text), want, "{text}");
            assert!(want.is_none() || mac_octets(text).is_none(), "{text} names no device");
        }
    }
}
