//! Host-isolation preflight checks (`H3`, `H7`–`H9`, `H13`–`H15`, `H17`, `H19`–`H21`, `H23` in
//! docs/HOST-ISOLATION-SCENARIOS.md): settings and background programs on the measuring host
//! that can look like a Wi-Fi, router or ISP fault.
//!
//! Only reads `/sys` and `/proc` (no root, no subprocesses). Every path is relative to `root`
//! so tests can run against a fake tree. The words are in `text/host.rs`.

use super::{Level, Line, item};
use crate::text::Phrase;
use crate::text::host as t;
use crate::text::report::VALUE;
use lw_model::IfaceRole;
use lw_sense::run_counters::LinkRead;
use lw_sense::sentinels::{radios, tunnels_up};
use std::path::{Path, PathBuf};

fn read_trim(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

fn read_u64(p: &Path) -> Option<u64> {
    read_trim(p)?.parse().ok()
}

/// Inputs from the live probe that a sysfs read cannot give.
#[derive(Debug, Default, Clone)]
pub struct Ctx {
    /// At least one monitored Wi-Fi interface is associated on 2.4 GHz.
    pub wifi_on_24ghz: bool,
    /// Two monitored interfaces share one IPv4 subnet.
    pub shared_subnet: bool,
    /// `[targets] dns_servers` is set (DNS probes do not depend on resolv.conf).
    pub dns_servers_configured: bool,
}

pub fn checks(root: &Path, ifaces: &[(String, IfaceRole)], ctx: &Ctx) -> Vec<Line> {
    let mut out = Vec::new();
    let net = root.join("sys/class/net");
    for (name, role) in ifaces {
        let base = net.join(name);
        if !base.exists() {
            continue;
        }
        if ctx.shared_subnet {
            out.push(rp_filter(root, name));
        }
        if *role == IfaceRole::Ethernet {
            out.extend(wired_phy(&base, name));
        }
        out.extend(bus_power(root, &base, name));
        out.extend(mac_and_mtu(&base, name, *role));
    }
    out.extend(skipped_tethers(&net, ifaces));
    out.extend(default_routes(root, ifaces));
    out.extend(local_resolver(root, ctx));
    out.extend(tunnels(&net, ifaces));
    out.extend(conntrack(root));
    out.extend(net_managers(root));
    out.extend(rfkill(root, ifaces, ctx));
    out
}

/// H8: Linux uses `max(conf/all, conf/<if>)` for `rp_filter`; strict (1) drops replies that
/// arrive on the second interface of a shared subnet.
fn rp_filter(root: &Path, iface: &str) -> Line {
    let conf = root.join("proc/sys/net/ipv4/conf");
    let all = read_u64(&conf.join("all/rp_filter")).unwrap_or(0);
    let dev = read_u64(&conf.join(iface).join("rp_filter")).unwrap_or(0);
    let eff = all.max(dev);
    item(
        if eff == 1 { Level::Fail } else { Level::Ok },
        t::RP_FILTER_NAME.arg("iface", iface),
        t::RP_FILTER_DETAIL.arg("eff", eff).arg("all", all).arg("iface", iface).arg("dev", dev),
        (eff == 1).then(|| t::RP_FILTER_FIX.p()),
    )
    .code("path_isolation")
}

/// H9: a loose cable or bad jack renegotiates down or produces CRC errors; the wired reference
/// path then looks like a router fault.
fn wired_phy(base: &Path, iface: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let link = LinkRead::read(base);
    if let (Some(speed), Some(duplex)) = (link.speed_mbps, link.duplex.as_deref()) {
        let half = duplex != "full";
        let slow = speed < 1000;
        let (level, fix) = if half {
            (Level::Fail, Some(&t::CABLE_HALF_FIX))
        } else if slow {
            (Level::Warn, Some(&t::CABLE_SLOW_FIX))
        } else {
            (Level::Ok, None)
        };
        // Review 0479 r1 f1: the known values get words in both languages; another value prints as read.
        let detail = match duplex {
            "full" => t::CABLE_DETAIL_FULL.arg("speed", speed),
            "half" => t::CABLE_DETAIL_HALF.arg("speed", speed),
            _ => t::CABLE_DETAIL.arg("speed", speed).arg("duplex", duplex),
        };
        out.push(item(level, t::CABLE_NAME.arg("iface", iface), detail, fix.map(|f| f.p())));
    }
    out.push(nic_errors(&link, iface));
    out
}

/// The error counts since boot. Only a count above 0 is evidence: a count that is not there is
/// unknown, and 0 does not prove a good cable, because some drivers never fill the field (task 0633).
fn nic_errors(link: &LinkRead, iface: &str) -> Line {
    let (crc, frame) = (link.rx_crc_errors, link.rx_frame_errors);
    let bad = [crc, frame].iter().flatten().any(|n| *n > 0);
    let level = match crc {
        _ if bad => Level::Warn,
        Some(_) => Level::Ok,
        None => Level::Info,
    };
    let zero = !bad && [crc, frame].contains(&Some(0));
    let detail = t::NIC_ERRORS_DETAIL
        .sub("crc", count(crc))
        .sub("frame", count(frame))
        .sub("changes", count(link.carrier_changes))
        .sub("note", if zero { t::NIC_ERRORS_ZERO.p() } else { VALUE.arg("v", "") });
    item(level, t::NIC_ERRORS_NAME.arg("iface", iface), detail, bad.then(|| t::NIC_ERRORS_FIX.p()))
}

/// A counter, or the words for one that is absent or not a number.
fn count(n: Option<u64>) -> Phrase {
    n.map_or_else(|| t::COUNT_NOT_READ.p(), |n| VALUE.arg("v", n))
}

/// Bus type of the device behind a netdev: "usb", "pci", or other.
fn bus_of(base: &Path) -> Option<String> {
    let sub = std::fs::read_link(base.join("device/subsystem")).ok()?;
    sub.file_name().map(|s| s.to_string_lossy().into_owned())
}

/// H3 / H20: USB autosuspend and PCIe runtime power management add wake-up latency and
/// short carrier drops even when `iw power_save` is off.
fn bus_power(root: &Path, base: &Path, iface: &str) -> Option<Line> {
    let bus = bus_of(base)?;
    // A USB netdev's `device` is the USB interface; power control lives on its parent device.
    let ctl: PathBuf = match bus.as_str() {
        "usb" => base.join("device/../power/control"),
        "pci" => base.join("device/power/control"),
        _ => return None,
    };
    let v = read_trim(&ctl)?;
    let auto = v == "auto";
    let fix = if bus == "usb" { &t::BUS_POWER_USB_FIX } else { &t::BUS_POWER_PCI_FIX };
    let policy = if bus == "pci" { read_trim(&root.join("sys/module/pcie_aspm/parameters/policy")) } else { None };
    let aspm = match policy.as_deref().and_then(aspm_policy) {
        Some(p) => t::BUS_POWER_ASPM.arg("policy", p),
        None => VALUE.arg("v", ""),
    };
    let detail = t::BUS_POWER_DETAIL.arg("bus", &bus).arg("value", &v).sub("aspm", aspm);
    Some(item(if auto { Level::Warn } else { Level::Ok }, t::BUS_POWER_NAME.arg("iface", iface), detail, auto.then(|| fix.p())))
}

/// The active policy is the bracketed word: `[default] performance powersave`.
fn aspm_policy(text: &str) -> Option<&str> {
    text.split_whitespace().find_map(|w| w.strip_prefix('[')?.strip_suffix(']'))
}

/// H19 / H21: a random MAC re-keys DHCP/ARP on the router; a small MTU breaks big packets
/// while small ICMP probes still pass.
fn mac_and_mtu(base: &Path, iface: &str, role: IfaceRole) -> Vec<Line> {
    let mut out = Vec::new();
    // 0 = permanent, 1 = random, 2 = stolen, 3 = set by user.
    if let Some(a) = read_trim(&base.join("addr_assign_type"))
        && a == "1"
    {
        let fix = if role == IfaceRole::Wifi { &t::MAC_WIFI_FIX } else { &t::MAC_WIRED_FIX };
        out.push(item(Level::Warn, t::MAC_NAME.arg("iface", iface), t::MAC_DETAIL.p(), Some(fix.p())).code("random_mac"));
    }
    if let Some(mtu) = read_u64(&base.join("mtu"))
        && mtu < 1500
    {
        out.push(item(Level::Warn, t::MTU_NAME.arg("iface", iface), t::MTU_DETAIL.arg("mtu", mtu), Some(t::MTU_FIX.p())));
    }
    out
}

/// Task 0473: each USB tethering link that auto mode does not measure (the rule is in
/// `lw_sense::link`), with the way to measure it. A link that the config names is measured: no line.
/// Interfaces that were not read give no line here: the line "interfaces" says it for auto mode.
fn skipped_tethers(net: &Path, monitored: &[(String, IfaceRole)]) -> Vec<Line> {
    lw_sense::link::skipped_tethers_in(net)
        .into_iter()
        .flatten()
        .filter(|s| !monitored.iter().any(|(n, _)| *n == s.iface))
        .map(|s| {
            let fix = t::TETHER_FIX.arg("iface", &s.iface);
            item(Level::Info, t::TETHER_NAME.arg("iface", &s.iface), t::TETHER_DETAIL.arg("driver", &s.driver), Some(fix))
        })
        .collect()
}

/// Default routes `(iface, metric)` from `/proc/net/route`.
fn parse_default_routes(text: &str) -> Vec<(String, u32)> {
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            // Iface Destination Gateway Flags RefCnt Use Metric Mask ...
            (f.len() >= 8 && f[1] == "00000000" && f[7] == "00000000").then(|| (f[0].to_string(), f[6].parse().unwrap_or(0)))
        })
        .collect()
}

/// H21: two default routes with the same metric let the kernel move unbound traffic (and the
/// host's own downloads) between interfaces during a run.
fn default_routes(root: &Path, ifaces: &[(String, IfaceRole)]) -> Option<Line> {
    let text = std::fs::read_to_string(root.join("proc/net/route")).ok()?;
    let mut routes = parse_default_routes(&text);
    if routes.len() < 2 {
        return None;
    }
    routes.sort_by_key(|(_, m)| *m);
    let tie = routes.windows(2).any(|w| w[0].1 == w[1].1 && w[0].0 != w[1].0);
    let list: Vec<String> = routes.iter().map(|(i, m)| format!("{i}={m}")).collect();
    let primary = &routes[0].0;
    let monitored = ifaces.iter().any(|(n, _)| n == primary);
    let note = if monitored { VALUE.arg("v", "") } else { t::ROUTES_PRIMARY.arg("iface", primary) };
    Some(item(
        if tie { Level::Warn } else { Level::Ok },
        t::ROUTES_NAME.p(),
        t::ROUTES_DETAIL.arg("list", list.join(", ")).sub("primary", note),
        tie.then(|| t::ROUTES_FIX.p()),
    ))
}

/// H14: a local caching resolver (127.0.0.x) hides the upstream DNS server.
fn local_resolver(root: &Path, ctx: &Ctx) -> Option<Line> {
    let text = std::fs::read_to_string(root.join("etc/resolv.conf")).ok()?;
    let servers: Vec<std::net::IpAddr> = text
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            (it.next() == Some("nameserver")).then(|| it.next()).flatten()
        })
        .filter_map(|s| s.parse().ok())
        .collect();
    let local = !servers.is_empty() && servers.iter().all(|a| a.is_loopback());
    if !local {
        return Some(item(Level::Ok, t::DNS_NAME.p(), t::DNS_SERVERS.arg("n", servers.len()), None));
    }
    let resolved_upstream = root.join("run/systemd/resolve/resolv.conf").exists();
    let warn = !resolved_upstream && !ctx.dns_servers_configured;
    let detail = if resolved_upstream {
        &t::DNS_STUB
    } else if ctx.dns_servers_configured {
        &t::DNS_CONFIGURED
    } else {
        &t::DNS_LOCAL_ONLY
    };
    Some(item(if warn { Level::Warn } else { Level::Ok }, t::DNS_NAME.p(), detail.p(), warn.then(|| t::DNS_FIX.p())))
}

/// H7: tunnel or VPN interfaces can take the default route away from the physical path.
fn tunnels(net: &Path, monitored: &[(String, IfaceRole)]) -> Option<Line> {
    let names: Vec<String> = monitored.iter().map(|(n, _)| n.clone()).collect();
    let found = tunnels_up(net, &names)?;
    Some(if found.is_empty() {
        item(Level::Ok, t::VPN_NAME.p(), t::VPN_NONE.p(), None)
    } else {
        item(Level::Warn, t::VPN_NAME.p(), t::VPN_ACTIVE.arg("list", found.join(", ")), Some(t::VPN_FIX.p())).code("vpn_active")
    })
}

/// H15: a full conntrack table drops new flows silently inside the host kernel.
fn conntrack(root: &Path) -> Option<Line> {
    let nf = root.join("proc/sys/net/netfilter");
    let count = read_u64(&nf.join("nf_conntrack_count"))?;
    let max = read_u64(&nf.join("nf_conntrack_max")).filter(|m| *m > 0)?;
    let pct = count as f64 * 100.0 / max as f64;
    let net = root.join("sys/class/net");
    let mut virt: Vec<String> = std::fs::read_dir(&net)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| ["docker", "br-", "virbr", "podman", "cni", "lxc", "lxdbr", "veth"].iter().any(|p| n.starts_with(p)))
                .collect()
        })
        .unwrap_or_default();
    virt.sort();
    let veths = virt.iter().filter(|n| n.starts_with("veth")).count();
    virt.retain(|n| !n.starts_with("veth"));
    let bridges = if !virt.is_empty() || veths > 0 {
        let veth = if veths > 0 { t::CONNTRACK_VETH.arg("n", veths) } else { VALUE.arg("v", "") };
        t::CONNTRACK_BRIDGES.arg("list", virt.join(", ")).sub("veth", veth)
    } else {
        VALUE.arg("v", "")
    };
    let detail = t::CONNTRACK_DETAIL.arg("count", count).arg("max", max).arg("pct", format!("{pct:.0}")).sub("bridges", bridges);
    let lvl = if pct >= 90.0 {
        Level::Fail
    } else if pct >= 70.0 {
        Level::Warn
    } else {
        Level::Ok
    };
    Some(item(lvl, t::CONNTRACK_NAME.p(), detail, (lvl != Level::Ok).then(|| t::CONNTRACK_FIX.p())).code("conntrack_full"))
}

/// Process names of a running `/proc` tree.
fn process_names(root: &Path) -> Vec<String> {
    let Ok(d) = std::fs::read_dir(root.join("proc")) else { return Vec::new() };
    d.filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|e| read_trim(&e.path().join("comm")))
        .collect()
}

/// H13: two network managers fight over routes and DHCP leases (2–5 s gaps).
fn net_managers(root: &Path) -> Option<Line> {
    let procs = process_names(root);
    const MANAGERS: [(&str, &str); 6] = [
        ("NetworkManager", "NetworkManager"),
        ("systemd-network", "systemd-networkd"),
        ("dhcpcd", "dhcpcd"),
        ("connmand", "connman"),
        ("dhclient", "dhclient"),
        ("netplan", "netplan"),
    ];
    let found: Vec<&str> = MANAGERS.iter().filter(|(comm, _)| procs.iter().any(|p| p == comm)).map(|(_, n)| *n).collect();
    if procs.is_empty() {
        return None;
    }
    // NetworkManager starts dhclient itself in some setups; that pair is not a conflict.
    let conflict = found.iter().filter(|n| **n != "dhclient").count() >= 2;
    let detail = if found.is_empty() { t::MANAGERS_NONE.p() } else { VALUE.arg("v", found.join(", ")) };
    let lvl = if conflict { Level::Warn } else { Level::Ok };
    Some(item(lvl, t::MANAGERS_NAME.p(), detail, conflict.then(|| t::MANAGERS_FIX.p())).code("two_net_managers"))
}

/// H17 / H23: a soft-blocked radio, or Bluetooth active on a Wi-Fi+BT combo card at 2.4 GHz.
fn rfkill(root: &Path, ifaces: &[(String, IfaceRole)], ctx: &Ctx) -> Vec<Line> {
    let mut out = Vec::new();
    let Some(found) = radios(root) else { return out };
    let mut bt_on = false;
    let mut wlan_blocked = Vec::new();
    for r in found {
        let (soft, hard) = (r.soft == Some(true), r.hard == Some(true));
        match r.kind.as_str() {
            "bluetooth" if !soft && !hard => bt_on = true,
            "wlan" if soft || hard => wlan_blocked.push(if hard { t::RFKILL_HARD.arg("radio", &r.name) } else { VALUE.arg("v", &r.name) }),
            _ => {}
        }
    }
    let has_wifi = ifaces.iter().any(|(_, r)| *r == IfaceRole::Wifi);
    if has_wifi && !wlan_blocked.is_empty() {
        let detail = t::RFKILL_DETAIL.p().list("list", wlan_blocked, ", ");
        out.push(item(Level::Fail, t::RFKILL_NAME.p(), detail, Some(t::RFKILL_FIX.p())).code("wifi_blocked"));
    }
    if has_wifi && bt_on {
        let on24 = ctx.wifi_on_24ghz;
        let detail = if on24 { &t::BLUETOOTH_24 } else { &t::BLUETOOTH_OTHER };
        let lvl = if on24 { Level::Warn } else { Level::Ok };
        out.push(item(lvl, t::BLUETOOTH_NAME.p(), detail.p(), on24.then(|| t::BLUETOOTH_FIX.p())).code("bluetooth_24ghz"));
    }
    out
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tether_tests {
    //! Task 0473: `check` lists each tethering link that auto mode skips, with the hint to measure
    //! it. The rule is in lw-sense (`link::skipped_tethers_in`); this only formats it.
    //! Unix: each fake NIC has a driver symlink.
    #[cfg(unix)]
    use super::*;

    /// A USB NIC under the fake sysfs `net`: its driver link and its MAC.
    #[cfg(unix)]
    fn usb_nic(net: &Path, name: &str, driver: &str, mac: &str) {
        let dev = net.join(name).join("device");
        std::fs::create_dir_all(&dev).unwrap();
        std::fs::write(net.join(name).join("type"), "1\n").unwrap();
        std::fs::write(net.join(name).join("address"), format!("{mac}\n")).unwrap();
        std::os::unix::fs::symlink(format!("../../../bus/usb/drivers/{driver}"), dev.join("driver")).unwrap();
    }

    /// The tethering lines of `items`: (name, detail, fix).
    #[cfg(unix)]
    fn tether_lines(items: &[Line]) -> Vec<(String, String, String)> {
        items
            .iter()
            .filter(|i| i.name.starts_with("tethering"))
            .map(|i| (i.name.clone(), i.detail.clone(), i.fix.clone().unwrap_or_default()))
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn a_skipped_tethering_link_is_listed_with_the_interfaces_hint() {
        let root = std::env::temp_dir().join(format!("lw-hostcheck-tether-{}", uuid::Uuid::new_v4()));
        let net = root.join("sys/class/net");
        usb_nic(&net, "usb0", "rndis_host", "da:4f:1e:00:00:02");
        usb_nic(&net, "enx00e04c6", "cdc_ncm", "00:e0:4c:68:00:01"); // a dock: a path, no line

        let auto = checks(&root, &[("enx00e04c6".into(), IfaceRole::Ethernet)], &Ctx::default());
        let lines = tether_lines(&auto);
        assert_eq!(lines.len(), 1, "{lines:?}");
        let (name, detail, fix) = &lines[0];
        assert_eq!(name, "tethering usb0");
        assert!(detail.contains("rndis_host") && detail.contains("not measured"), "{detail}");
        assert!(fix.contains("[[interfaces]]") && fix.contains("\"usb0\""), "{fix}");

        // The config names usb0 (the config wins): it is measured, so no line.
        let named = checks(&root, &[("usb0".into(), IfaceRole::Ethernet)], &Ctx::default());
        assert_eq!(tether_lines(&named), [], "a configured link is measured");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
