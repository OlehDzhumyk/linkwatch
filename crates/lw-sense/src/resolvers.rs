//! The DNS servers that a path probes.

use std::net::Ipv4Addr;
use std::path::Path;

/// The servers that the path of `iface` probes. A global server can be out of reach for one path
/// (VPN, per-link resolver), so the first list that is not empty wins:
/// 1. `[targets] dns_servers`;
/// 2. the servers of this link, from the state files of systemd-networkd and systemd-resolved;
/// 3. the global list of [`resolv_conf_servers`].
///
/// An empty result means no DNS probe. The gateway is not a fallback: it may have no DNS
/// listener, which would give a false `DnsDown`. Known limit: without readable per-link files, a
/// global server that only a VPN reaches still gives `DnsDown` on the other paths.
pub fn for_path(iface: &str, configured: &[Ipv4Addr]) -> Vec<Ipv4Addr> {
    let per_link = || crate::link::ifindex_sysfs(iface).map_or_else(Vec::new, |i| per_link_in(Path::new("/run/systemd"), i));
    pick(configured, per_link, resolv_conf_servers)
}

fn pick(configured: &[Ipv4Addr], per_link: impl FnOnce() -> Vec<Ipv4Addr>, global: impl FnOnce() -> Vec<Ipv4Addr>) -> Vec<Ipv4Addr> {
    if !configured.is_empty() {
        return configured.to_vec();
    }
    let own = per_link();
    if own.is_empty() { global() } else { own }
}

/// IPv4 servers of the link `ifindex` below `run_systemd` (`/run/systemd`): `DNS=` of the
/// networkd link state, else `SERVERS=` of resolved (links that networkd does not manage). Both
/// are private systemd files: a missing or unreadable one gives no servers.
fn per_link_in(run_systemd: &Path, ifindex: u32) -> Vec<Ipv4Addr> {
    for (dir, key) in [("netif/links", "DNS="), ("resolve/netif", "SERVERS=")] {
        let Ok(text) = std::fs::read_to_string(run_systemd.join(dir).join(ifindex.to_string())) else {
            continue;
        };
        let servers = parse_server_list(&text, key);
        if !servers.is_empty() {
            return servers;
        }
    }
    Vec::new()
}

/// The space-separated servers after `key`. An entry is `address[:port][%iface][#name]`; one with
/// a port other than 53 is left out, because the probe asks port 53 only.
fn parse_server_list(text: &str, key: &str) -> Vec<Ipv4Addr> {
    text.lines()
        .filter_map(|l| l.strip_prefix(key))
        .flat_map(str::split_whitespace)
        .filter_map(|entry| {
            let addr = entry.split(['#', '%']).next()?;
            addr.strip_suffix(":53").unwrap_or(addr).parse::<Ipv4Addr>().ok()
        })
        .filter(|a| !a.is_loopback())
        .collect()
}

/// IPv4 name servers from `/etc/resolv.conf`, plus the upstream servers of
/// systemd-resolved from `/run/systemd/resolve/resolv.conf`. Loopback
/// addresses (the 127.0.0.53 stub) are skipped. Order kept, duplicates removed.
pub fn resolv_conf_servers() -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    for p in ["/etc/resolv.conf", "/run/systemd/resolve/resolv.conf"] {
        if let Ok(t) = std::fs::read_to_string(p) {
            for a in parse_resolv_conf(&t) {
                if !out.contains(&a) {
                    out.push(a);
                }
            }
        }
    }
    out
}

fn parse_resolv_conf(text: &str) -> Vec<Ipv4Addr> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            (it.next() == Some("nameserver")).then(|| it.next()).flatten()
        })
        .filter_map(|s| s.parse::<Ipv4Addr>().ok())
        .filter(|a| !a.is_loopback())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(last: u8) -> Ipv4Addr {
        Ipv4Addr::new(192, 0, 2, last)
    }

    #[test]
    fn resolv_conf_skips_stub_and_junk() {
        let t =
            "# comment\nnameserver 127.0.0.53\nnameserver 192.168.0.1\nnameserver ::1\nnameserver\nsearch lan\nnameserver 1.1.1.1 extra\n";
        assert_eq!(parse_resolv_conf(t), vec![Ipv4Addr::new(192, 168, 0, 1), Ipv4Addr::new(1, 1, 1, 1)]);
    }

    #[test]
    fn a_path_probes_configured_then_its_own_then_the_global_servers() {
        let (cfg, link, global) = (vec![ip(1)], vec![ip(2)], vec![ip(4)]);
        // (configured, per link, global, result)
        let cases = [
            (cfg.clone(), link.clone(), global.clone(), cfg),
            (Vec::new(), link.clone(), global.clone(), link),
            (Vec::new(), Vec::new(), global.clone(), global),
            // Only a local stub: no DNS probe.
            (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        ];
        let got: Vec<_> = cases.iter().map(|(c, l, g, _)| pick(c, || l.clone(), || g.clone())).collect();
        assert_eq!(got, cases.map(|c| c.3));
    }

    #[test]
    fn per_link_servers_come_from_the_networkd_and_resolved_files_of_the_link() {
        let run = std::env::temp_dir().join(format!("lw-sense-dns-{}", uuid::Uuid::new_v4()));
        let (networkd, resolved) = (run.join("netif/links"), run.join("resolve/netif"));
        std::fs::create_dir_all(&networkd).unwrap();
        std::fs::create_dir_all(&resolved).unwrap();
        std::fs::write(networkd.join("2"), "ADMIN_STATE=configured\nDNS=192.0.2.1 2001:db8::1 192.0.2.2#dns.example\n").unwrap();
        std::fs::write(resolved.join("3"), "LLMNR=yes\nSERVERS=127.0.0.1 192.0.2.7:5353 192.0.2.8%wlo1\n").unwrap();
        let got = [per_link_in(&run, 2), per_link_in(&run, 3), per_link_in(&run, 4)];
        std::fs::remove_dir_all(&run).unwrap();
        // A server on another port is left out: the probe asks port 53 only.
        assert_eq!(got, [vec![ip(1), ip(2)], vec![ip(8)], Vec::new()]);
    }
}
