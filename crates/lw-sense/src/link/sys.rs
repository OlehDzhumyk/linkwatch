//! The interface reads of Linux: sysfs, procfs and `getifaddrs(3)`. The pair for the other systems
//! is `sys_other.rs`.

use super::arp::{parse_arp_entries, pick_arp_entry};
use super::ipv6::{parse_if_inet6, parse_route_gateway6};
use super::{ArpEntry, IfaceIndex, SYS_NET, is_virtual_name, parse_hex_u32, parse_route_gateway, pick_ipv4, prefix_from_mask, valid_name};
use crate::model::{IfaceRole, Link6, LinkState};
use std::net::Ipv4Addr;
use std::path::Path;

/// `IFF_UP` from `<net/if.h>`.
const IFF_UP: u32 = 0x1;
/// The longest `address` file read: 17 characters and a newline, with room to spare.
const ADDRESS_MAX: u64 = 64;

/// This system gives the link of an interface, so a path can be measured.
pub const READS_LINKS: bool = true;

/// [`super::read`]; `v6` false: the IPv6 files are not read and the IPv6 part stays empty (`[targets]
/// ipv6 = "off"`, review 0462 r1 f2). Linux always reads the link: a failed file read keeps the meaning
/// it always had here (for example, no `carrier` file is no carrier), so a session does not change.
pub fn read_with(iface: &str, v6: bool) -> Option<LinkState> {
    if !valid_name(iface) {
        return Some(LinkState::default());
    }
    let base = Path::new(SYS_NET).join(iface);
    if !base.exists() {
        return Some(LinkState::default());
    }
    let carrier = carrier_of(&base);
    let up = is_up(&base, carrier);
    let gateway = std::fs::read_to_string("/proc/net/route").ok().and_then(|t| parse_route_gateway(&t, iface));
    let (ipv4, prefix_len) = match ipv4_of(iface, gateway) {
        Some((a, p)) => (Some(a), Some(p)),
        None => (None, None),
    };
    Some(LinkState {
        v6: if v6 { read6(iface) } else { Default::default() },
        present: true,
        up,
        carrier,
        ipv4,
        prefix_len,
        gateway,
        // Counters since the kernel made the interface, only for a person who reads the line: a failed read is 0. The traffic
        // of a tick comes from `counters::Counters`, which knows "not read".
        rx_bytes: read_u64(&base.join("statistics/rx_bytes")).unwrap_or(0),
        tx_bytes: read_u64(&base.join("statistics/tx_bytes")).unwrap_or(0),
    })
}

/// The carrier of the interface with the sysfs directory `base`. The file returns EINVAL while the
/// interface is administratively down: no carrier.
fn carrier_of(base: &Path) -> bool {
    read_trim(&base.join("carrier")).is_some_and(|s| s == "1")
}

/// Layer 1 is usable: the sysfs directory `base` of an interface and its `carrier` say so.
/// `operstate` "unknown" is from a driver that does not set it (kernel
/// Documentation/networking/operstates.rst): then the carrier decides. `IFF_RUNNING` is not
/// asked: sysfs `flags` never holds it.
fn is_up(base: &Path, carrier: bool) -> bool {
    let operstate = read_trim(&base.join("operstate")).unwrap_or_default();
    let flags = read_trim(&base.join("flags")).and_then(|s| parse_hex_u32(&s)).unwrap_or(0);
    flags & IFF_UP != 0 && (operstate == "up" || (operstate == "unknown" && carrier))
}

/// Packets received on `iface` since the kernel made the interface.
pub fn rx_packets(iface: &str) -> Option<u64> {
    if !valid_name(iface) {
        return None;
    }
    let p = Path::new(SYS_NET).join(iface).join("statistics/rx_packets");
    read_trim(&p)?.parse().ok()
}

/// The IPv6 part of the link state of `iface`.
fn read6(iface: &str) -> Link6 {
    let addrs = std::fs::read_to_string("/proc/net/if_inet6").map(|t| parse_if_inet6(&t, iface)).unwrap_or_default();
    let gateway6 = std::fs::read_to_string("/proc/net/ipv6_route").ok().and_then(|t| parse_route_gateway6(&t, iface));
    Link6 { gateway6, ..addrs }
}

/// [`super::detect_role`] under the sysfs directory `root` (a fake one in tests). Linux always gives
/// a role: an interface that is not there or has no readable `type` is `Other`. A configured
/// interface can appear after the start, so it must stay a path (task 0627).
pub fn detect_role_in(root: &Path, iface: &str) -> Option<IfaceRole> {
    if !valid_name(iface) {
        return Some(IfaceRole::Other);
    }
    let base = root.join(iface);
    if base.join("wireless").exists() || base.join("phy80211").exists() {
        return Some(IfaceRole::Wifi);
    }
    // type 1 = ARPHRD_ETHER; a `device` link means real hardware.
    let is_ether = read_trim(&base.join("type")).is_some_and(|t| t == "1");
    Some(if is_ether && base.join("device").exists() { IfaceRole::Ethernet } else { IfaceRole::Other })
}

/// The names of all interfaces under the sysfs directory `root`, sorted. None: the directory cannot
/// be read.
pub(super) fn net_names(root: &Path) -> Option<Vec<String>> {
    let dir = std::fs::read_dir(root).ok()?;
    let mut out: Vec<String> =
        dir.filter_map(|e| e.ok()).filter_map(|e| e.file_name().into_string().ok()).filter(|n| valid_name(n)).collect();
    out.sort();
    Some(out)
}

/// The physical, non-virtual ones of [`net_names`].
pub(super) fn physical_names(root: &Path) -> Option<Vec<String>> {
    Some(net_names(root)?.into_iter().filter(|n| !is_virtual_name(n) && root.join(n).join("device").exists()).collect())
}

fn read_trim(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

pub(crate) fn read_u64(p: &Path) -> Option<u64> {
    read_trim(p).and_then(|s| s.parse().ok())
}

/// Primary IPv4 address and prefix length of `iface` via `getifaddrs(3)`,
/// preferring the address whose subnet contains `gateway` when multiple addresses exist.
fn ipv4_of(iface: &str, gateway: Option<Ipv4Addr>) -> Option<(Ipv4Addr, u8)> {
    let addrs = nix::ifaddrs::getifaddrs().ok()?;
    let list: Vec<(Ipv4Addr, u8)> = addrs
        .filter(|a| a.interface_name == iface)
        .filter_map(|ifa| {
            let sin = ifa.address.as_ref().and_then(|a| a.as_sockaddr_in())?;
            let prefix = ifa.netmask.as_ref().and_then(|m| m.as_sockaddr_in()).map_or(32, |m| prefix_from_mask(m.ip()));
            Some((sin.ip(), prefix))
        })
        .collect();
    pick_ipv4(&list, gateway)
}

/// Interface kernel index from `/sys/class/net/<iface>/ifindex`. A name that no
/// interface can have is `Gone`.
pub fn ifindex_sysfs(iface: &str) -> IfaceIndex {
    ifindex_in(Path::new(SYS_NET), iface)
}

/// [`ifindex_sysfs`] under the sysfs directory `root` (a fake one in tests).
pub(crate) fn ifindex_in(root: &Path, iface: &str) -> IfaceIndex {
    if !valid_name(iface) {
        return IfaceIndex::Gone;
    }
    IfaceIndex::of_sysfs(read_trim(&root.join(iface).join("ifindex")).as_deref())
}

/// The entry of `ip` in `/proc/net/arp`, optionally filtered to `iface`.
pub fn arp_entry(ip: Ipv4Addr, iface: Option<&str>) -> Option<ArpEntry> {
    let text = std::fs::read_to_string("/proc/net/arp").ok()?;
    pick_arp_entry(parse_arp_entries(&text), ip, iface)
}

/// Name of the kernel driver behind the interface with the sysfs directory `iface_dir` (the last
/// part of the `device/driver` link), if any.
pub(super) fn driver_of(iface_dir: &Path) -> Option<String> {
    let link = std::fs::read_link(iface_dir.join("device/driver")).ok()?;
    link.file_name().map(|s| s.to_string_lossy().into_owned())
}

/// The first octet of the MAC of the interface in `iface_dir`. None: no or no readable `address`.
pub(super) fn mac_first_octet(iface_dir: &Path) -> Option<u8> {
    use std::io::Read;
    let mut text = String::new();
    let read = std::fs::File::open(iface_dir.join("address")).and_then(|f| f.take(ADDRESS_MAX).read_to_string(&mut text));
    read.ok().and_then(|_| u8::from_str_radix(text.trim().split(':').next()?, 16).ok())
}

/// The kernel index of the interface `iface`, asked from the kernel.
pub(crate) fn index_of(iface: &str) -> Option<u32> {
    nix::net::if_::if_nametoindex(iface).ok().filter(|i| *i > 0)
}

/// The name of the interface with the kernel index `index`.
pub(crate) fn name_of(index: u32) -> Option<String> {
    nix::net::if_::if_indextoname(index).ok().and_then(|c| c.into_string().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_from_sysfs() {
        let base = std::env::temp_dir().join(format!("lw-sense-up-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).unwrap();
        // (flags, operstate, carrier file, up). sysfs `flags` never holds IFF_RUNNING (0x40).
        let cases = [
            ("0x1003", "up", Some("1"), true),
            ("0x1003", "unknown", Some("1"), true),
            ("0x1043", "unknown", Some("1"), true),
            ("0x1003", "unknown", Some("0"), false),
            ("0x1003", "unknown", None, false),
            ("0x1002", "unknown", Some("1"), false),
            ("0x1003", "down", Some("0"), false),
            ("0x1003", "dormant", Some("1"), false),
        ];
        for (flags, operstate, carrier, up) in cases {
            std::fs::write(base.join("flags"), format!("{flags}\n")).unwrap();
            std::fs::write(base.join("operstate"), format!("{operstate}\n")).unwrap();
            match carrier {
                Some(c) => std::fs::write(base.join("carrier"), c).unwrap(),
                None => drop(std::fs::remove_file(base.join("carrier"))),
            }
            assert_eq!(is_up(&base, carrier_of(&base)), up, "{flags} {operstate} {carrier:?}");
        }
        std::fs::remove_dir_all(&base).unwrap();
    }
}
