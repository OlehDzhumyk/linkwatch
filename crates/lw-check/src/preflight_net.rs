//! Network checks of `check`: ICMP permission, interfaces with a real probe, ARP in one subnet.

use crate::{Item, Level, item, read_trim};
use lw_config::Config;
use lw_model::{IfaceRole, LinkState, ProbeResult, as_v4};
use lw_sense::{link, probe};
use std::net::Ipv4Addr;
use std::time::Duration;

/// Unprivileged ICMP.
pub(crate) fn icmp_permission(out: &mut Vec<Item>) {
    let gid = nix::unistd::getgid().as_raw();
    match read_trim("/proc/sys/net/ipv4/ping_group_range") {
        Some(r) => {
            let mut it = r.split_whitespace().filter_map(|x| x.parse::<u64>().ok());
            let (lo, hi) = (it.next().unwrap_or(1), it.next().unwrap_or(0));
            let ok = (lo..=hi).contains(&(gid as u64)) || nix::unistd::geteuid().is_root();
            out.push(
                item(
                    if ok { Level::Ok } else { Level::Fail },
                    "icmp permission",
                    format!("ping_group_range {r}, gid {gid}"),
                    (!ok).then_some("sysctl -w net.ipv4.ping_group_range='0 2147483647' (see deploy/90-linkwatch.conf)"),
                )
                .code("icmp_permission"),
            );
        }
        None => out.push(item(Level::Warn, "icmp permission", "cannot read ping_group_range", None)),
    }
}

/// What the interface checks found for the later checks.
pub(crate) struct IfaceScan {
    /// The interface and its masked IPv4 network.
    pub(crate) subnets: Vec<(String, u32)>,
    /// The gateway of the first interface that has one.
    pub(crate) first_gw: Option<Ipv4Addr>,
}

/// Interfaces, links, a real probe on each.
pub(crate) async fn interfaces(cfg: &Config, ifaces: &[(String, IfaceRole)], out: &mut Vec<Item>) -> IfaceScan {
    let mut scan = IfaceScan { subnets: Vec::new(), first_gw: None };
    for (name, role) in ifaces {
        let l = link::read(name);
        let label = format!("iface {name} ({role:?})");
        let ip = match address(label.clone(), *role, &l) {
            Ok(ip) => ip,
            Err(line) => {
                out.push(line);
                continue;
            }
        };
        if let (Some(p), true) = (l.prefix_len, true) {
            scan.subnets.push((name.clone(), u32::from(ip) & (u32::MAX.checked_shl(32 - p as u32).unwrap_or(0))));
        }
        match l.gateway.or(cfg.targets.gateway.and_then(as_v4)) {
            Some(gw) => {
                if scan.first_gw.is_none() {
                    scan.first_gw = Some(gw);
                }
                let r = probe::icmp::ping(name, gw.into(), Duration::from_millis(900)).await;
                out.push(gateway_line(label, ip, gw, r));
            }
            None => out.push(item(
                Level::Warn,
                label,
                format!("{ip}, no default route on this interface"),
                Some("the monitor needs a gateway per interface (a route with a higher metric is enough)"),
            )),
        }
    }
    scan
}

/// The address of the path, or the line that says why the path has none.
fn address(label: String, role: IfaceRole, l: &LinkState) -> Result<Ipv4Addr, Item> {
    if !l.present {
        return Err(item(Level::Fail, label, "not present", Some("check the name with `ip link`")));
    }
    if !l.carrier {
        let fix = if role == IfaceRole::Wifi { "connect Wi-Fi to the network under test" } else { "plug the cable into a router LAN port" };
        return Err(item(Level::Warn, label, "no carrier / not associated", Some(fix)));
    }
    l.ipv4.ok_or_else(|| item(Level::Fail, label, "no IPv4 address", Some("enable DHCP on this interface")))
}

/// The line of the one ping to the gateway.
fn gateway_line(label: String, ip: Ipv4Addr, gw: Ipv4Addr, r: ProbeResult) -> Item {
    item(
        if r.ok { Level::Ok } else { Level::Fail },
        label,
        format!("{ip}, gateway {gw}: {}", if r.ok { format!("{:.1} ms", r.rtt_ms.unwrap_or(0.0)) } else { r.err.unwrap_or_default() }),
        (!r.ok).then_some("if error is 'permission', see icmp permission; otherwise the router does not answer on this path"),
    )
}

/// Two interfaces in one subnet: ARP flux would mix up the paths. Returns whether they share one.
pub(crate) fn arp_same_subnet(subnets: &[(String, u32)], out: &mut Vec<Item>) -> bool {
    let mut same = false;
    for i in 0..subnets.len() {
        for j in i + 1..subnets.len() {
            same |= subnets[i].1 == subnets[j].1;
        }
    }
    if same {
        let ai = read_trim("/proc/sys/net/ipv4/conf/all/arp_ignore").unwrap_or_default();
        let aa = read_trim("/proc/sys/net/ipv4/conf/all/arp_announce").unwrap_or_default();
        let ok = ai == "1" && aa == "2";
        out.push(
            item(
                if ok { Level::Ok } else { Level::Fail },
                "arp (same subnet)",
                format!("arp_ignore={ai} arp_announce={aa}"),
                (!ok).then_some("install deploy/90-linkwatch.conf to /etc/sysctl.d and run `sysctl --system` (done by install.sh)"),
            )
            .code("path_isolation"),
        );
    }
    same
}
