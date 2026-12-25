//! The IPv4 neighbour table, `/proc/net/arp`: which MAC an address has.

use super::{arp_entry, parse_hex_u32};
use crate::model::{group_mac, mac_octets, mac_text};
use std::net::Ipv4Addr;

/// A complete entry of `/proc/net/arp`. It has a MAC that names a device, or a group MAC, in lower case.
#[derive(Clone, PartialEq, Eq)]
pub struct ArpEntry {
    pub ip: Ipv4Addr,
    /// The MAC that names a device ([`mac_octets`]).
    pub mac: Option<String>,
    /// The multicast or broadcast MAC ([`group_mac`]). Never the identity of a router (task 0700).
    pub group_mac: Option<String>,
    pub iface: String,
    /// `ATF_PERM`: a person or a program wrote the entry. The kernel never asks the network for it, so
    /// it does not say which device has the address now.
    pub permanent: bool,
}

impl ArpEntry {
    /// `None`: `mac` names no device and no group (all zeros, a placeholder, a broken text).
    pub fn of(ip: Ipv4Addr, mac: &str, iface: &str, permanent: bool) -> Option<Self> {
        let (device, group) = (mac_octets(mac).map(mac_text), group_mac(mac).map(mac_text));
        (device.is_some() || group.is_some()).then(|| Self { ip, mac: device, group_mac: group, iface: iface.into(), permanent })
    }
}

/// MAC address of `ip` from `/proc/net/arp`, optionally filtered to `iface`.
pub fn arp_mac(ip: Ipv4Addr, iface: Option<&str>) -> Option<String> {
    arp_entry(ip, iface).and_then(|e| e.mac)
}

/// The entry of `ip`, optionally filtered to `iface`: one whose MAC names a device before one with a
/// group MAC.
pub(super) fn pick_arp_entry(entries: Vec<ArpEntry>, ip: Ipv4Addr, iface: Option<&str>) -> Option<ArpEntry> {
    let of_ip = entries.into_iter().filter(|e| e.ip == ip && iface.is_none_or(|i| i == e.iface));
    // The first one of the smallest key: `false` is a MAC that names a device.
    of_ip.min_by_key(|e| e.mac.is_none())
}

/// Parses `/proc/net/arp` lines into `(ip, mac_lowercase, iface)` for the complete entries whose MAC
/// names a device.
pub fn parse_arp_table(text: &str) -> Vec<(Ipv4Addr, String, String)> {
    parse_arp_entries(text).into_iter().filter_map(|e| Some((e.ip, e.mac?, e.iface))).collect()
}

pub(super) fn parse_arp_entries(text: &str) -> Vec<ArpEntry> {
    /// `ATF_COM` and `ATF_PERM` from `<net/if_arp.h>`.
    const COMPLETE: u32 = 0x2;
    const PERMANENT: u32 = 0x4;
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 {
            continue;
        }
        let Ok(ip) = f[0].parse::<Ipv4Addr>() else { continue };
        let Some(flags) = parse_hex_u32(f[2]) else { continue };
        if flags & COMPLETE == 0 {
            continue;
        }
        out.extend(ArpEntry::of(ip, f[3], f[5], flags & PERMANENT != 0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arp_parsing() {
        let arp = "\
IP address       HW type     Flags       HW address            Mask     Device
192.168.0.1      0x1         0x2         02:00:00:00:00:04     *        wlo1
1.1.1.1          0x1         0x0         00:00:00:00:00:00     *        enp1s0
192.168.0.1      0x1         0x2         02:00:00:00:00:04     *        enp1s0
192.0.2.1        0x1         0x6         02:00:00:00:00:05     *        enp1s0
192.0.2.2        0x1         0x4         00:00:00:00:00:00     *        enp1s0
192.0.2.3        0x1         0x2         02:00:00:00:00:00     *        enp1s0
192.0.2.4        0x1         0x6         ff:ff:ff:ff:ff:ff     *        enp1s0
192.0.2.5        0x1         0x6         01:00:5e:00:00:01     *        enp1s0
bad line
";
        let entries = parse_arp_table(arp);
        assert_eq!(
            entries,
            vec![
                (Ipv4Addr::new(192, 168, 0, 1), "02:00:00:00:00:04".into(), "wlo1".into()),
                (Ipv4Addr::new(192, 168, 0, 1), "02:00:00:00:00:04".into(), "enp1s0".into()),
                (Ipv4Addr::new(192, 0, 2, 1), "02:00:00:00:00:05".into(), "enp1s0".into()),
            ]
        );
        // Only the entry with the flag 0x4 is permanent (task 0570).
        let of_devices = parse_arp_entries(arp).into_iter().filter(|e| e.mac.is_some());
        assert_eq!(of_devices.map(|e| e.permanent).collect::<Vec<_>>(), [false, false, true]);
    }

    /// Task 0700: a group MAC of an entry has its own field, and a device entry of the same address wins.
    #[test]
    fn a_group_mac_is_no_device_mac_of_the_arp_table() {
        let arp = "\
IP address       HW type     Flags       HW address            Mask     Device
192.0.2.1        0x1         0x2         03:BF:00:00:00:01     *        eth0
192.0.2.1        0x1         0x2         02:00:00:00:00:04     *        wlo1
192.0.2.2        0x1         0x2         ff:ff:ff:ff:ff:ff     *        eth0
192.0.2.3        0x1         0x6         01:00:5e:00:00:01     *        eth0
192.0.2.4        0x1         0x2         00:00:00:00:00:00     *        eth0
192.0.2.5        0x1         0x0         03:bf:00:00:00:01     *        eth0
";
        let read = |last, iface| {
            let e = pick_arp_entry(parse_arp_entries(arp), Ipv4Addr::new(192, 0, 2, last), iface)?;
            Some((e.mac, e.group_mac, e.permanent))
        };
        let (device, group) = (|m: &str| Some((Some(m.into()), None, false)), |m: &str, p| Some((None, Some(m.into()), p)));
        for (case, last, iface, want) in [
            ("multicast", 1, Some("eth0"), group("03:bf:00:00:00:01", false)),
            ("the same address on another path", 1, Some("wlo1"), device("02:00:00:00:00:04")),
            ("any path: the device entry is the second one", 1, None, device("02:00:00:00:00:04")),
            ("broadcast", 2, None, group("ff:ff:ff:ff:ff:ff", false)),
            ("permanent", 3, None, group("01:00:5e:00:00:01", true)),
            ("all zeros", 4, None, None),
            ("not complete", 5, None, None),
        ] {
            assert_eq!(read(last, iface), want, "{case}");
        }
        assert_eq!(parse_arp_table(arp).len(), 1, "the LAN list has device entries only");
    }
}
