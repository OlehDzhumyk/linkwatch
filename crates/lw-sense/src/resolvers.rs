//! The DNS servers that a path probes.

use crate::model::as_v4;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;

/// The servers that every path probes, in the order of the rotation. The first list that is not
/// empty wins:
/// 1. `[targets] dns_servers`;
/// 2. the per-link servers of the links `ifaces` (state files of systemd-networkd and
///    systemd-resolved): the servers that every link with a list has, else all of them
///    ([`shared`]);
/// 3. the global list of [`resolv_conf_servers`].
///
/// All paths ask the same server in the same tick ([`server_of_round`], task 0303): the verdict
/// compares paths in the same second. An empty result means no DNS probe. The gateway is not a
/// fallback: it may have no DNS listener, which would give a false `DnsDown`. Known limits: a
/// server that only one link reaches (VPN, per-link resolver, paths on different networks) gives
/// `DnsDown` on the other paths when it is asked, and that can name a path.
///
/// The result is IPv4: the server of a probe is stored in `ProbeResult.server` (ADR 0012 rule 2).
/// The config check refuses an IPv6 entry of `configured`.
pub fn for_paths<'a>(ifaces: impl IntoIterator<Item = &'a str>, configured: &[IpAddr]) -> Vec<Ipv4Addr> {
    let configured: Vec<Ipv4Addr> = configured.iter().copied().filter_map(as_v4).collect();
    let links: Vec<Option<u32>> = ifaces.into_iter().map(crate::link::ifindex_sysfs).collect();
    for_links_in(Path::new("/run/systemd"), &links, &configured, resolv_conf_servers)
}

/// [`for_paths`] for the links `ifindexes` (`None`: index not known) below `run_systemd`.
fn for_links_in(
    run_systemd: &Path,
    ifindexes: &[Option<u32>],
    configured: &[Ipv4Addr],
    global: impl FnOnce() -> Vec<Ipv4Addr>,
) -> Vec<Ipv4Addr> {
    let per_link = || shared(ifindexes.iter().map(|i| i.map_or_else(Vec::new, |i| per_link_in(run_systemd, i))));
    pick(configured, per_link, global)
}

/// The server that every path asks in the DNS round `round` (0, 1, 2, ...): the servers in turn.
/// `None` without servers. A dead server among working ones fails every other round only, which
/// `DNS_FAILS_TO_COUNT` (2 in a row) hides: such a server is not reported.
pub fn server_of_round(servers: &[Ipv4Addr], round: u64) -> Option<Ipv4Addr> {
    let n = u64::try_from(servers.len()).ok().filter(|n| *n > 0)?;
    servers.get(usize::try_from(round % n).ok()?).copied()
}

fn pick(configured: &[Ipv4Addr], per_link: impl FnOnce() -> Vec<Ipv4Addr>, global: impl FnOnce() -> Vec<Ipv4Addr>) -> Vec<Ipv4Addr> {
    if !configured.is_empty() {
        return configured.to_vec();
    }
    let own = per_link();
    if own.is_empty() { global() } else { own }
}

/// The servers of the links that have a list: those in every list (in the order of the first
/// list), else, when no server is in all of them, every server once. A link without a list does
/// not count. Paths on one network share their servers; paths on different networks share none.
fn shared(lists: impl IntoIterator<Item = Vec<Ipv4Addr>>) -> Vec<Ipv4Addr> {
    let lists: Vec<Vec<Ipv4Addr>> = lists.into_iter().filter(|l| !l.is_empty()).collect();
    let Some(first) = lists.first() else { return Vec::new() };
    let mut common: Vec<Ipv4Addr> = first.iter().filter(|a| lists.iter().all(|l| l.contains(a))).copied().collect();
    if common.is_empty() {
        common = lists.into_iter().flatten().collect();
    }
    let mut out = Vec::new();
    for a in common {
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out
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
    fn paths_probe_configured_then_link_then_global_servers() {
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

    /// Task 0303: the servers of two links, as `for_paths` reads them from the systemd files.
    /// Rows: (servers of link 2, servers of link 3, the list that every path rotates over).
    #[test]
    fn every_path_rotates_over_one_list_from_the_files_of_all_links() {
        let (a, b, w, e1, e2, global) = (ip(1), ip(2), ip(10), ip(20), ip(21), ip(53));
        let rows = [
            // Case B: one network; B is a server of Wi-Fi only. Every path asks A.
            (vec![a, b], vec![a], vec![a]),
            // Different networks: no common server, so all of them (known limit).
            (vec![w], vec![e1, e2], vec![w, e1, e2]),
            // Case A: Ethernet has no per-link list; it asks the Wi-Fi server too.
            (vec![w], Vec::new(), vec![w]),
            (Vec::new(), Vec::new(), vec![global]),
        ];
        for (l2, l3, want) in rows {
            let run = std::env::temp_dir().join(format!("lw-sense-dns-{}", uuid::Uuid::new_v4()));
            let links = run.join("netif/links");
            std::fs::create_dir_all(&links).unwrap();
            for (index, list) in [(2, &l2), (3, &l3)] {
                let text: Vec<String> = list.iter().map(ToString::to_string).collect();
                std::fs::write(links.join(index.to_string()), format!("DNS={}\n", text.join(" "))).unwrap();
            }
            let got = for_links_in(&run, &[Some(2), Some(3), None], &[], || vec![global]);
            let configured = for_links_in(&run, &[Some(2), Some(3)], &[ip(9)], || vec![global]);
            std::fs::remove_dir_all(&run).unwrap();
            assert_eq!(got, want, "links {l2:?} and {l3:?}");
            assert_eq!(configured, vec![ip(9)], "configured servers win");
        }
    }

    #[test]
    fn the_rotation_takes_the_servers_in_turn() {
        let (a, b) = (ip(1), ip(2));
        let rounds: Vec<_> = (0..4).map(|r| server_of_round(&[a, b], r)).collect();
        assert_eq!(rounds, [Some(a), Some(b), Some(a), Some(b)]);
        assert_eq!(server_of_round(&[], 3), None, "no server: no DNS probe");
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
