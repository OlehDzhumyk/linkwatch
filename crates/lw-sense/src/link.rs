//! Interface link state from sysfs, procfs and `getifaddrs(3)`; the IPv6 part in [`ipv6`].
//!
//! Everything here is synchronous and cheap (a few small file reads), so it is
//! safe to call from async code once per tick. Nothing panics: a missing
//! interface or unreadable file gives `present = false` or default values. A list, a role or an
//! index that this system does not give has its own answer (task 0627).

use crate::model::{EventKind, HostAlertCause, HostAlertKind, IfaceRole, LinkState, group_mac, mac_octets, mac_text};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::Path;

mod found;
mod ipv6;
// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "link/sys_other.rs"]
mod sys;
#[cfg(all(test, target_os = "linux"))]
#[expect(unreachable_pub, reason = "on Linux the pair is compiled only for its test")]
mod sys_other;
mod tether;

pub use found::{AddressNames, Candidates};
pub use sys::{READS_LINKS, arp_entry, detect_role_in, ifindex_sysfs, read_with, rx_packets};
pub(crate) use sys::{ifindex_in, index_of, name_of, read_u64};
pub use tether::{SkippedTether, skipped_tethers_in};

/// The sysfs directory of the network interfaces.
pub const SYS_NET: &str = "/sys/class/net";

/// Reads the current layer-1/3 state of `iface`, with its IPv6 part. `None`: nobody read it (this
/// system has no reader), which is not "no link". An interface that is not there is a read link with
/// `present` false.
pub fn read(iface: &str) -> Option<LinkState> {
    read_with(iface, true)
}

/// Wi-Fi if sysfs has `wireless` or `phy80211`, Ethernet if it is a physical
/// ARPHRD_ETHER device, otherwise Other. None: this system does not say it.
pub fn detect_role(iface: &str) -> Option<IfaceRole> {
    detect_role_in(Path::new(SYS_NET), iface)
}

/// Physical interfaces that are worth monitoring, sorted by name. No virtual interface and no USB
/// phone tethering link (task 0471); both auto mode and hot-add read this one list. None: the
/// interfaces were not read, which is not "there is none".
pub fn list_candidates() -> Option<Candidates> {
    list_candidates_in(Path::new(SYS_NET))
}

/// [`list_candidates`] under the sysfs directory `root` (a fake one in tests; task 0434).
pub fn list_candidates_in(root: &Path) -> Option<Candidates> {
    let names = sys::physical_names(root)?.into_iter().filter(|n| !tether::is_usb_tether(root, n));
    let with_role = names.map(|n| {
        let r = detect_role_in(root, &n);
        (n, r)
    });
    Some(with_role.collect())
}

/// The interfaces that can hold an address of this host on the home network, best first (task
/// 0523): the [`list_candidates_in`] ones, then the `named` ones (`[[interfaces]]`), then the rest
/// by name, for example a bridge `br0`. The rest has no loopback, container, virtual machine or VPN
/// interface; `named` can name one. A name here says nothing about an address or a link. When the
/// interfaces cannot be read, only the `named` ones are here, and `all_read` is false.
pub fn address_names_in(root: &Path, named: &[String]) -> AddressNames {
    let read = (|| Some((list_candidates_in(root)?, sys::net_names(root)?, crate::sentinels::tunnels_up(root, named)?)))();
    let all_read = read.is_some();
    // Not read: `all_read` tells the caller that the empty lists are no answer.
    let (physical, all, tunnels) = read.unwrap_or_default();
    let rest = all.into_iter().filter(|n| n != "lo" && !is_guest_or_vpn_name(n) && !tunnels.contains(n));
    let mut names: Vec<String> = Vec::new();
    for n in physical.into_names().chain(named.iter().cloned()).chain(rest) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    AddressNames { names, all_read }
}

/// Name prefixes of the interfaces that the software for containers, virtual machines and VPNs
/// makes. A bridge of the owner (`br0`, `br-lan`) is not here.
const GUEST_OR_VPN: [&str; 15] =
    ["docker", "veth", "tun", "tap", "virbr", "wg", "vnet", "lxc", "lxdbr", "incusbr", "podman", "cni", "flannel", "vmnet", "vboxnet"];

fn is_guest_or_vpn_name(n: &str) -> bool {
    GUEST_OR_VPN.iter().any(|p| n.starts_with(p)) || is_docker_network_name(n)
}

/// The default bridge name of a Docker network: `br-` and the first 12 hex digits of its id.
fn is_docker_network_name(n: &str) -> bool {
    n.strip_prefix("br-").is_some_and(|id| id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// No path to measure: loopback, any bridge, and the names of [`GUEST_OR_VPN`].
fn is_virtual_name(n: &str) -> bool {
    n == "lo" || n.starts_with("br") || is_guest_or_vpn_name(n)
}

/// Interface names are at most 15 bytes and must not contain path parts.
pub(crate) fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() < 16 && !n.contains('/') && n != "." && n != ".."
}

fn parse_hex_u32(s: &str) -> Option<u32> {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()
}

/// Finds the default route (destination 0, flag RTF_GATEWAY) of `iface` in
/// `/proc/net/route`. Addresses there are hex in host (little-endian) order.
fn parse_route_gateway(text: &str, iface: &str) -> Option<Ipv4Addr> {
    const RTF_UP: u32 = 0x1;
    const RTF_GATEWAY: u32 = 0x2;
    let mut best: Option<(u32, Ipv4Addr)> = None;
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 8 || f[0] != iface {
            continue;
        }
        let (Some(dst), Some(gw), Some(flags), Some(mask)) =
            (parse_hex_u32(f[1]), parse_hex_u32(f[2]), parse_hex_u32(f[3]), parse_hex_u32(f[7]))
        else {
            continue;
        };
        let metric: u32 = f[6].parse().unwrap_or(u32::MAX);
        if dst == 0 && mask == 0 && flags & RTF_UP != 0 && flags & RTF_GATEWAY != 0 && gw != 0 {
            let addr = Ipv4Addr::from(gw.to_le_bytes());
            if best.is_none_or(|(m, _)| metric < m) {
                best = Some((metric, addr));
            }
        }
    }
    best.map(|(_, a)| a)
}

fn prefix_from_mask(mask: Ipv4Addr) -> u8 {
    u32::from(mask).count_ones() as u8
}

fn pick_ipv4(addrs: &[(Ipv4Addr, u8)], gateway: Option<Ipv4Addr>) -> Option<(Ipv4Addr, u8)> {
    if let Some(gw) = gateway
        && let Some(hit) = addrs.iter().copied().find(|&(ip, p)| in_subnet(gw, ip, p))
    {
        return Some(hit);
    }
    addrs.first().copied()
}

/// True when `addr` is inside the subnet `net/prefix`.
pub fn in_subnet(addr: Ipv4Addr, net: Ipv4Addr, prefix: u8) -> bool {
    if prefix == 0 {
        return true;
    }
    let p = u32::from(prefix.min(32));
    let mask = u32::MAX << (32 - p);
    u32::from(addr) & mask == u32::from(net) & mask
}

/// The kernel index of an interface, as one read gives it. "Unreadable" has its own name, because
/// "gone" is a driver reset for [`IfindexWatch`] (task 0627).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IfaceIndex {
    /// Never 0: the kernel gives no interface that index.
    Known(u32),
    /// The system has no such interface now.
    Gone,
    /// The read says nothing about the interface.
    Unreadable,
}

impl IfaceIndex {
    /// The index; None when it is not known, for a caller that needs no reason.
    pub fn known(self) -> Option<u32> {
        match self {
            Self::Known(idx) => Some(idx),
            Self::Gone | Self::Unreadable => None,
        }
    }

    /// The index from the text of the sysfs file `ifindex`. Linux has the file as long as it has the
    /// interface, and a read during the removal is an error too: so each failed read is "gone", also
    /// one that fails for one tick for another cause. That was the rule before task 0627; the
    /// result of a Linux session must not change.
    fn of_sysfs(text: Option<&str>) -> Self {
        match text.and_then(|t| t.parse().ok()) {
            Some(0) => Self::Unreadable,
            Some(idx) => Self::Known(idx),
            None => Self::Gone,
        }
    }
}

/// Driver resets: the interface went away, or the kernel gave it a new index (the driver or the
/// USB device made the interface again). Fed once per tick, so the event has the time of the tick
/// that saw the reset begin, not the time of a slow poll or of the return of the interface.
#[derive(Debug, Default)]
pub struct IfindexWatch {
    last: HashMap<String, KnownIndex>,
}

/// The last index of an interface, and whether the interface is gone since then.
#[derive(Debug, Clone, Copy)]
struct KnownIndex {
    idx: u32,
    gone: bool,
}

impl IfindexWatch {
    /// Takes the index `idx` of `iface` in this tick; an unreadable one is no information. Returns
    /// the `DriverReset` alert in the first tick without the interface, or when the index changed in
    /// one tick. The return after a gap gives no second alert: the alert of the gap already has the
    /// time the reset began.
    pub fn observe(&mut self, iface: &str, idx: IfaceIndex) -> Option<EventKind> {
        let Some(k) = self.last.get_mut(iface) else {
            if let IfaceIndex::Known(idx) = idx {
                self.last.insert(iface.to_string(), KnownIndex { idx, gone: false });
            }
            return None;
        };
        match idx {
            IfaceIndex::Unreadable => None,
            IfaceIndex::Gone if k.gone => None,
            IfaceIndex::Gone => {
                k.gone = true;
                Some(driver_reset(iface, HostAlertCause::Gone, format!("{iface}: interface gone (kernel ifindex {})", k.idx)))
            }
            IfaceIndex::Known(idx) => {
                let prev = std::mem::replace(k, KnownIndex { idx, gone: false });
                (!prev.gone && prev.idx != idx).then(|| {
                    driver_reset(iface, HostAlertCause::IndexChange, format!("{iface}: kernel ifindex changed {} -> {idx}", prev.idx))
                })
            }
        }
    }
}

/// `Gone` has the exact time of the reset; `IndexChange` only bounds it (attribution uses this).
fn driver_reset(iface: &str, cause: HostAlertCause, detail: String) -> EventKind {
    EventKind::HostAlert { alert: HostAlertKind::DriverReset, iface: Some(iface.to_string()), detail, cause: Some(cause) }
}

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
fn pick_arp_entry(entries: Vec<ArpEntry>, ip: Ipv4Addr, iface: Option<&str>) -> Option<ArpEntry> {
    let of_ip = entries.into_iter().filter(|e| e.ip == ip && iface.is_none_or(|i| i == e.iface));
    // The first one of the smallest key: `false` is a MAC that names a device.
    of_ip.min_by_key(|e| e.mac.is_none())
}

/// Parses `/proc/net/arp` lines into `(ip, mac_lowercase, iface)` for the complete entries whose MAC
/// names a device.
pub fn parse_arp_table(text: &str) -> Vec<(Ipv4Addr, String, String)> {
    parse_arp_entries(text).into_iter().filter_map(|e| Some((e.ip, e.mac?, e.iface))).collect()
}

fn parse_arp_entries(text: &str) -> Vec<ArpEntry> {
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

    const ROUTE: &str = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
enp1s0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
wlo1\t00000000\t0100A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
wlo1\t0000A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n\
wlo1\t00000000\t0200A8C0\t0003\t0\t0\t900\t00000000\t0\t0\t0\n\
bad line\n";

    #[test]
    fn route_gateway_per_iface() {
        assert_eq!(parse_route_gateway(ROUTE, "wlo1"), Some(Ipv4Addr::new(192, 168, 0, 1)));
        assert_eq!(parse_route_gateway(ROUTE, "enp1s0"), Some(Ipv4Addr::new(192, 168, 1, 1)));
        assert_eq!(parse_route_gateway(ROUTE, "eth9"), None);
        assert_eq!(parse_route_gateway("", "wlo1"), None);
    }

    #[test]
    fn subnet_and_prefix() {
        assert_eq!(prefix_from_mask(Ipv4Addr::new(255, 255, 255, 0)), 24);
        assert!(in_subnet(Ipv4Addr::new(10, 0, 0, 5), Ipv4Addr::new(10, 0, 0, 1), 24));
        assert!(!in_subnet(Ipv4Addr::new(10, 0, 0, 1), Ipv4Addr::new(192, 168, 0, 1), 24));
        assert!(in_subnet(Ipv4Addr::new(1, 2, 3, 4), Ipv4Addr::new(9, 9, 9, 9), 0));
    }

    #[test]
    fn virtual_names() {
        for n in ["lo", "docker0", "veth12", "br-x", "tun0", "virbr0"] {
            assert!(is_virtual_name(n), "{n}");
        }
        assert!(!is_virtual_name("wlo1"));
        assert!(!valid_name("../x"));
        // Linux: another system reads no link.
        #[cfg(target_os = "linux")]
        assert_eq!(["does-not-exist0", "../../etc"].map(|n| read(n).map(|l| l.present)), [Some(false); 2], "read, and not there");
        assert_eq!(ifindex_sysfs("../x").known(), None);
    }

    /// Task 0523: the names for the address list, by a fake sysfs. `br-cafe` is hex but too short for
    /// a Docker network. Linux: another system lists none.
    #[cfg(target_os = "linux")]
    #[test]
    fn address_names_have_bridges_and_no_container_or_vpn() {
        let root = tempfile::tempdir().unwrap();
        let add = |name: &str, kind: &str, device: bool| {
            let dir = root.path().join(name);
            std::fs::create_dir_all(if device { dir.join("device") } else { dir.clone() }).unwrap();
            std::fs::write(dir.join("type"), kind).unwrap();
            std::fs::write(dir.join("operstate"), "unknown\n").unwrap();
        };
        for name in ["wlo1", "enp1s0"] {
            add(name, "1\n", true);
        }
        for name in
            ["br0", "br-lan", "vmbr0", "macvlan0", "lo", "docker0", "br-0123456789ab", "veth12", "virbr0", "podman0", "cni0", "lxdbr0"]
        {
            add(name, "1\n", false);
        }
        add("br-cafe", "1\n", false);
        // A VPN by its name, and one that only its type tells (`ARPHRD_NONE`).
        for name in ["wg0", "tun0", "tailscale0", "office"] {
            add(name, "65534\n", false);
        }
        let names = |named: &[String]| {
            let found = address_names_in(root.path(), named);
            assert!(found.all_read, "{found:?}");
            found.names
        };
        assert_eq!(names(&[]), ["enp1s0", "wlo1", "br-cafe", "br-lan", "br0", "macvlan0", "vmbr0"]);
        // `[[interfaces]]` names a bridge, a VPN and a physical one: the physical ones stay first.
        let named = ["vmbr0", "office", "wlo1"].map(String::from);
        assert_eq!(names(&named), ["enp1s0", "wlo1", "vmbr0", "office", "br-cafe", "br-lan", "br0", "macvlan0"]);
        // The interfaces to measure did not change.
        assert_eq!(list_candidates_in(root.path()).unwrap().into_names().collect::<Vec<_>>(), ["enp1s0", "wlo1"]);
    }

    /// Task 0627: a list that was not read is not an empty one. On Linux the directory is not there; on
    /// another system no directory is read. A configured name stays.
    #[test]
    fn an_unread_interface_list_is_not_an_empty_one() {
        let root = tempfile::tempdir().unwrap();
        let missing = root.path().join("net");
        assert_eq!(list_candidates_in(&missing), None);
        assert_eq!(skipped_tethers_in(&missing), None);
        let named = ["br0", "br0"].map(String::from);
        assert_eq!(address_names_in(&missing, &named), AddressNames { names: vec!["br0".into()], all_read: false });
        // Control: a directory without an interface was read.
        #[cfg(target_os = "linux")]
        {
            assert_eq!(list_candidates_in(root.path()), Some(Candidates::default()));
            assert_eq!(address_names_in(root.path(), &named), AddressNames { names: vec!["br0".into()], all_read: true });
        }
    }

    /// The rule of the Linux reader (task 0627): each failed read is "gone", as before.
    #[test]
    fn the_index_file_gives_an_index_or_gone() {
        let rows = [
            (Some("3"), IfaceIndex::Known(3)),
            (Some("0"), IfaceIndex::Unreadable),
            (Some(""), IfaceIndex::Gone),
            (None, IfaceIndex::Gone),
        ];
        for (text, want) in rows {
            assert_eq!(IfaceIndex::of_sysfs(text), want, "{text:?}");
        }
        assert_eq!([IfaceIndex::Known(3), IfaceIndex::Gone, IfaceIndex::Unreadable].map(IfaceIndex::known), [Some(3), None, None]);
    }

    #[test]
    fn a_new_ifindex_is_a_driver_reset_once() {
        use IfaceIndex::{Gone, Known, Unreadable};
        let mut w = IfindexWatch::default();
        let seen: Vec<bool> = [Known(3), Known(3), Unreadable, Known(7), Known(7), Gone, Gone, Known(9), Known(9)]
            .into_iter()
            .map(|i| w.observe("wlo1", i).is_some())
            .collect();
        assert_eq!(
            seen,
            [false, false, false, true, false, true, false, false, false],
            "first index, same, unreadable, new index, same, gone (the reset begins), still gone, back, same"
        );
        let mut w3 = IfindexWatch::default();
        w3.observe("wlo1", Known(3));
        let Some(EventKind::HostAlert { detail, cause, .. }) = w3.observe("wlo1", Gone) else { panic!("a gap is a reset") };
        assert_eq!((detail.as_str(), cause), ("wlo1: interface gone (kernel ifindex 3)", Some(HostAlertCause::Gone)));
        let ev = IfindexWatch { last: HashMap::from([("wlo1".into(), KnownIndex { idx: 3, gone: false })]) }.observe("wlo1", Known(7));
        let Some(EventKind::HostAlert { alert, iface, detail, cause }) = ev else { panic!("{ev:?}") };
        assert_eq!(
            (alert, iface.as_deref(), detail.as_str(), cause),
            (HostAlertKind::DriverReset, Some("wlo1"), "wlo1: kernel ifindex changed 3 -> 7", Some(HostAlertCause::IndexChange))
        );
        assert!(w.observe("eth0", Known(9)).is_none(), "each interface has its own index");
    }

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

    #[test]
    fn pick_ipv4_prefers_gateway_subnet() {
        let addrs = [(Ipv4Addr::new(10, 10, 0, 2), 24), (Ipv4Addr::new(192, 168, 0, 250), 24)];
        assert_eq!(pick_ipv4(&addrs, Some(Ipv4Addr::new(192, 168, 0, 1))), Some((Ipv4Addr::new(192, 168, 0, 250), 24)));
        assert_eq!(pick_ipv4(&addrs, Some(Ipv4Addr::new(172, 16, 0, 1))), Some((Ipv4Addr::new(10, 10, 0, 2), 24)));
        assert_eq!(pick_ipv4(&addrs, None), Some((Ipv4Addr::new(10, 10, 0, 2), 24)));
        assert_eq!(pick_ipv4(&[], Some(Ipv4Addr::new(192, 168, 0, 1))), None);
    }
}
