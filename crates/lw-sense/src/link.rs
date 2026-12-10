//! Interface link state from sysfs, procfs and `getifaddrs(3)`; the IPv6 part in [`ipv6`].
//!
//! Everything here is synchronous and cheap (a few small file reads), so it is
//! safe to call from async code once per tick. Nothing panics: a missing
//! interface or unreadable file gives `present = false` or default values.

use crate::model::{EventKind, HostAlertCause, HostAlertKind, IfaceRole, LinkState};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::Path;

mod ipv6;
mod tether;

pub use tether::{SkippedTether, skipped_tethers_in};

/// The sysfs directory of the network interfaces.
pub const SYS_NET: &str = "/sys/class/net";
/// `IFF_UP` from `<net/if.h>`.
const IFF_UP: u32 = 0x1;

/// Reads the current layer-1/3 state of `iface`, with its IPv6 part.
pub fn read(iface: &str) -> LinkState {
    read_with(iface, true)
}

/// [`read`]; `v6` false: the IPv6 files are not read and the IPv6 part stays empty (`[targets]
/// ipv6 = "off"`, review 0462 r1 f2).
pub fn read_with(iface: &str, v6: bool) -> LinkState {
    if !valid_name(iface) {
        return LinkState::default();
    }
    let base = Path::new(SYS_NET).join(iface);
    if !base.exists() {
        return LinkState::default();
    }
    let carrier = carrier_of(&base);
    let up = is_up(&base, carrier);
    let gateway = std::fs::read_to_string("/proc/net/route").ok().and_then(|t| parse_route_gateway(&t, iface));
    let (ipv4, prefix_len) = match ipv4_of(iface, gateway) {
        Some((a, p)) => (Some(a), Some(p)),
        None => (None, None),
    };
    LinkState {
        v6: if v6 { ipv6::read(iface) } else { Default::default() },
        present: true,
        up,
        carrier,
        ipv4,
        prefix_len,
        gateway,
        rx_bytes: read_u64(&base.join("statistics/rx_bytes")).unwrap_or(0),
        tx_bytes: read_u64(&base.join("statistics/tx_bytes")).unwrap_or(0),
    }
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

/// Packets received on `iface` since boot.
pub fn rx_packets(iface: &str) -> Option<u64> {
    if !valid_name(iface) {
        return None;
    }
    let p = Path::new(SYS_NET).join(iface).join("statistics/rx_packets");
    read_trim(&p)?.parse().ok()
}

/// Wi-Fi if sysfs has `wireless` or `phy80211`, Ethernet if it is a physical
/// ARPHRD_ETHER device, otherwise Other.
pub fn detect_role(iface: &str) -> IfaceRole {
    detect_role_in(Path::new(SYS_NET), iface)
}

/// [`detect_role`] under the sysfs directory `root` (a fake one in tests).
pub fn detect_role_in(root: &Path, iface: &str) -> IfaceRole {
    if !valid_name(iface) {
        return IfaceRole::Other;
    }
    let base = root.join(iface);
    if base.join("wireless").exists() || base.join("phy80211").exists() {
        return IfaceRole::Wifi;
    }
    // type 1 = ARPHRD_ETHER; a `device` link means real hardware.
    let is_ether = read_trim(&base.join("type")).is_some_and(|t| t == "1");
    if is_ether && base.join("device").exists() { IfaceRole::Ethernet } else { IfaceRole::Other }
}

/// Physical interfaces that are worth monitoring, sorted by name. No virtual interface and no USB
/// phone tethering link (task 0471); both auto mode and hot-add read this one list.
pub fn list_candidates() -> Vec<(String, IfaceRole)> {
    list_candidates_in(Path::new(SYS_NET))
}

/// [`list_candidates`] under the sysfs directory `root` (a fake one in tests; task 0434).
pub fn list_candidates_in(root: &Path) -> Vec<(String, IfaceRole)> {
    physical_names(root)
        .into_iter()
        .filter(|n| !tether::is_usb_tether(root, n))
        .map(|n| {
            let r = detect_role_in(root, &n);
            (n, r)
        })
        .collect()
}

/// The names of the physical, non-virtual interfaces under the sysfs directory `root`, sorted.
fn physical_names(root: &Path) -> Vec<String> {
    let Ok(dir) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out: Vec<String> = dir
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| valid_name(n) && !is_virtual_name(n))
        .filter(|n| root.join(n).join("device").exists())
        .collect();
    out.sort();
    out
}

fn is_virtual_name(n: &str) -> bool {
    n == "lo" || ["docker", "veth", "br", "tun", "tap", "virbr", "wg", "vnet", "lxc"].iter().any(|p| n.starts_with(p))
}

/// Interface names are at most 15 bytes and must not contain path parts.
pub(crate) fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() < 16 && !n.contains('/') && n != "." && n != ".."
}

fn read_trim(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

pub(crate) fn read_u64(p: &Path) -> Option<u64> {
    read_trim(p).and_then(|s| s.parse().ok())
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

/// True when `addr` is inside the subnet `net/prefix`.
pub fn in_subnet(addr: Ipv4Addr, net: Ipv4Addr, prefix: u8) -> bool {
    if prefix == 0 {
        return true;
    }
    let p = u32::from(prefix.min(32));
    let mask = u32::MAX << (32 - p);
    u32::from(addr) & mask == u32::from(net) & mask
}

/// Interface kernel index from `/sys/class/net/<iface>/ifindex`.
pub fn ifindex_sysfs(iface: &str) -> Option<u32> {
    if !valid_name(iface) {
        return None;
    }
    read_trim(&Path::new(SYS_NET).join(iface).join("ifindex"))?.parse().ok()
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
    /// Takes the index `idx` of `iface` in this tick (`None`: the interface is gone; `Some(0)`:
    /// unreadable, no information). Returns the `DriverReset` alert in the first tick without the
    /// interface, or when the index changed in one tick. The return after a gap gives no second
    /// alert: the alert of the gap already has the time the reset began.
    pub fn observe(&mut self, iface: &str, idx: Option<u32>) -> Option<EventKind> {
        if idx == Some(0) {
            return None;
        }
        let Some(k) = self.last.get_mut(iface) else {
            if let Some(idx) = idx {
                self.last.insert(iface.to_string(), KnownIndex { idx, gone: false });
            }
            return None;
        };
        match idx {
            None if k.gone => None,
            None => {
                k.gone = true;
                Some(driver_reset(iface, HostAlertCause::Gone, format!("{iface}: interface gone (kernel ifindex {})", k.idx)))
            }
            Some(idx) => {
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

/// Parses `/proc/net/arp` lines into `(ip, mac_lowercase, iface)` for valid complete entries.
pub fn parse_arp_table(text: &str) -> Vec<(Ipv4Addr, String, String)> {
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 {
            continue;
        }
        let Ok(ip) = f[0].parse::<Ipv4Addr>() else { continue };
        let Some(flags) = parse_hex_u32(f[2]) else { continue };
        if flags & 0x2 == 0 {
            continue;
        }
        let mac = f[3].to_ascii_lowercase();
        if mac.len() != 17 || mac == "00:00:00:00:00:00" {
            continue;
        }
        out.push((ip, mac, f[5].to_string()));
    }
    out
}

/// MAC address of `ip` from `/proc/net/arp`, optionally filtered to `iface`.
pub fn arp_mac(ip: Ipv4Addr, iface: Option<&str>) -> Option<String> {
    let text = std::fs::read_to_string("/proc/net/arp").ok()?;
    parse_arp_table(&text).into_iter().find(|(a, _, dev)| *a == ip && iface.is_none_or(|i| i == dev)).map(|(_, mac, _)| mac)
}

/// DHCP server address for `iface` from `/run/systemd/netif/leases/<ifindex>`, if readable.
pub fn dhcp_server(iface: &str) -> Option<Ipv4Addr> {
    let idx = ifindex_sysfs(iface)?;
    let path = Path::new("/run/systemd/netif/leases").join(idx.to_string());
    let text = std::fs::read_to_string(path).ok()?;
    crate::lease::parse_systemd_lease_server(&text)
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
        assert!(!read("does-not-exist0").present);
        assert!(!read("../../etc").present);
        assert!(ifindex_sysfs("../x").is_none());
    }

    #[test]
    fn a_new_ifindex_is_a_driver_reset_once() {
        let mut w = IfindexWatch::default();
        let seen: Vec<bool> = [Some(3), Some(3), Some(0), Some(7), Some(7), None, None, Some(9), Some(9)]
            .into_iter()
            .map(|i| w.observe("wlo1", i).is_some())
            .collect();
        assert_eq!(
            seen,
            [false, false, false, true, false, true, false, false, false],
            "first index, same, unreadable, new index, same, gone (the reset begins), still gone, back, same"
        );
        let mut w3 = IfindexWatch::default();
        w3.observe("wlo1", Some(3));
        let Some(EventKind::HostAlert { detail, cause, .. }) = w3.observe("wlo1", None) else { panic!("a gap is a reset") };
        assert_eq!((detail.as_str(), cause), ("wlo1: interface gone (kernel ifindex 3)", Some(HostAlertCause::Gone)));
        let ev = IfindexWatch { last: HashMap::from([("wlo1".into(), KnownIndex { idx: 3, gone: false })]) }.observe("wlo1", Some(7));
        let Some(EventKind::HostAlert { alert, iface, detail, cause }) = ev else { panic!("{ev:?}") };
        assert_eq!(
            (alert, iface.as_deref(), detail.as_str(), cause),
            (HostAlertKind::DriverReset, Some("wlo1"), "wlo1: kernel ifindex changed 3 -> 7", Some(HostAlertCause::IndexChange))
        );
        assert!(w.observe("eth0", Some(9)).is_none(), "each interface has its own index");
    }

    #[test]
    fn arp_parsing() {
        let arp = "\
IP address       HW type     Flags       HW address            Mask     Device
192.168.0.1      0x1         0x2         02:00:00:00:00:04     *        wlo1
1.1.1.1          0x1         0x0         00:00:00:00:00:00     *        enp1s0
192.168.0.1      0x1         0x2         02:00:00:00:00:04     *        enp1s0
bad line
";
        let entries = parse_arp_table(arp);
        assert_eq!(
            entries,
            vec![
                (Ipv4Addr::new(192, 168, 0, 1), "02:00:00:00:00:04".into(), "wlo1".into()),
                (Ipv4Addr::new(192, 168, 0, 1), "02:00:00:00:00:04".into(), "enp1s0".into()),
            ]
        );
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
