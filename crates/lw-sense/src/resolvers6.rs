//! The IPv6 DNS servers of the host, for the `dns6` AAAA probe (task 0462, ADR 0012 `dns6`).
//!
//! The IPv4 resolver set ([`crate::resolvers`]) keeps IPv4 servers only (ADR 0012 rule 2); an
//! IPv6 server of the same files goes here. Known limits: one list for every path, and a
//! link-local server is left out, because it belongs to one link only. No address of this list
//! reaches a log line.

use std::net::Ipv6Addr;
use std::path::Path;

/// The IPv6 servers of the paths `ifaces`: the per-link servers of the links (the state files of
/// systemd-networkd and systemd-resolved), then the global ones (`/etc/resolv.conf` and the
/// upstream file of systemd-resolved). Order kept, duplicates removed.
pub fn v6_for_paths<'a>(ifaces: impl IntoIterator<Item = &'a str>) -> Vec<Ipv6Addr> {
    let links: Vec<Option<u32>> = ifaces.into_iter().map(crate::link::ifindex_sysfs).collect();
    let global = ["/etc/resolv.conf", "/run/systemd/resolve/resolv.conf"].map(|p| std::fs::read_to_string(p).unwrap_or_default());
    servers_in(Path::new("/run/systemd"), &links, &global)
}

/// [`v6_for_paths`] with the files below `run_systemd` and the texts `resolv_confs`.
fn servers_in(run_systemd: &Path, ifindexes: &[Option<u32>], resolv_confs: &[String]) -> Vec<Ipv6Addr> {
    let per_link = ifindexes.iter().flatten().flat_map(|i| per_link_in(run_systemd, *i));
    let global = resolv_confs.iter().flat_map(|t| parse_resolv_conf(t));
    let mut out = Vec::new();
    for a in per_link.chain(global) {
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

/// The IPv6 servers of each path `ifindexes`, in path order (the list that [`v6_for_paths`] gives
/// every path).
#[cfg(test)] // the tick uses it from the fix commit on
fn lists_in(run_systemd: &Path, ifindexes: &[Option<u32>], resolv_confs: &[String]) -> Vec<Vec<Ipv6Addr>> {
    let all = servers_in(run_systemd, ifindexes, resolv_confs);
    ifindexes.iter().map(|_| all.clone()).collect()
}

/// IPv6 servers of the link `ifindex`: `DNS=` of the networkd link state, else `SERVERS=` of
/// resolved (as [`crate::resolvers`] reads the IPv4 ones).
fn per_link_in(run_systemd: &Path, ifindex: u32) -> Vec<Ipv6Addr> {
    for (dir, key) in [("netif/links", "DNS="), ("resolve/netif", "SERVERS=")] {
        let Ok(text) = std::fs::read_to_string(run_systemd.join(dir).join(ifindex.to_string())) else { continue };
        let servers: Vec<Ipv6Addr> =
            text.lines().filter_map(|l| l.strip_prefix(key)).flat_map(str::split_whitespace).filter_map(parse_entry).collect();
        if !servers.is_empty() {
            return servers;
        }
    }
    Vec::new()
}

/// IPv6 `nameserver` lines of a `resolv.conf` text.
fn parse_resolv_conf(text: &str) -> Vec<Ipv6Addr> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            (it.next() == Some("nameserver")).then(|| it.next()).flatten()
        })
        .filter_map(parse_entry)
        .collect()
}

/// A server entry `address`, `address%iface` or `[address]:port%iface#name`, when it is an IPv6
/// server on port 53 that another host can be (not loopback, link-local, multicast,
/// unspecified or IPv4-mapped).
fn parse_entry(entry: &str) -> Option<Ipv6Addr> {
    let entry = entry.split(['#', '%']).next()?;
    let addr = match entry.strip_prefix('[') {
        Some(rest) => {
            let (addr, port) = rest.split_once(']')?;
            (port.is_empty() || port == ":53").then_some(addr)?
        }
        None => entry,
    };
    let a: Ipv6Addr = addr.parse().ok()?;
    let local_only = a.is_loopback() || a.is_unspecified() || a.is_multicast() || a.segments()[0] & 0xffc0 == 0xfe80;
    (!local_only && a.to_ipv4_mapped().is_none()).then_some(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &str) -> Ipv6Addr {
        s.parse().unwrap()
    }

    #[test]
    fn an_entry_is_an_ipv6_server_on_port_53_of_another_host() {
        let rows: &[(&str, Option<&str>)] = &[
            ("2001:db8::53", Some("2001:db8::53")),
            ("[2001:db8::53]:53%eth0#dns.example", Some("2001:db8::53")),
            ("[2001:db8::53]", Some("2001:db8::53")),
            ("fd00::1", Some("fd00::1")),
            ("[2001:db8::53]:853", None),
            ("fe80::1%3", None),
            ("::1", None),
            ("::ffff:192.0.2.1", None),
            ("192.0.2.1", None),
            ("junk", None),
        ];
        let wrong: Vec<_> = rows.iter().filter(|(e, want)| parse_entry(e) != want.map(a)).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    /// Task 0462 hard case "resolver set with both families": the IPv4 entries stay in the IPv4
    /// set, the IPv6 ones come here; the per-link list first, then the global one, once each.
    #[test]
    fn the_ipv6_servers_come_from_the_link_then_the_global_list() {
        let run = std::env::temp_dir().join(format!("lw-sense-dns6-{}", uuid::Uuid::new_v4()));
        let links = run.join("netif/links");
        std::fs::create_dir_all(&links).unwrap();
        std::fs::write(links.join("2"), "DNS=192.0.2.1 2001:db8::1 fe80::1%2\n").unwrap();
        let conf = "nameserver 127.0.0.53\nnameserver 192.0.2.1\nnameserver 2001:db8::2\nnameserver 2001:db8::1\n".to_string();
        let got = servers_in(&run, &[Some(2), Some(9), None], &[conf]);
        let only_v4 = servers_in(&run, &[Some(9)], &["nameserver 192.0.2.1\n".into()]);
        std::fs::remove_dir_all(&run).unwrap();
        assert_eq!(got, [a("2001:db8::1"), a("2001:db8::2")]);
        assert_eq!(only_v4, Vec::<Ipv6Addr>::new(), "an IPv4-only host has no IPv6 server");
    }

    /// Review 0462 r1 f1: two paths on different networks. Each path asks only the servers of its
    /// own link, then the global ones: a server of the other link is never in its list.
    #[test]
    fn each_path_gets_only_the_servers_of_its_own_link() {
        let run = std::env::temp_dir().join(format!("lw-sense-dns6-{}", uuid::Uuid::new_v4()));
        let links = run.join("netif/links");
        std::fs::create_dir_all(&links).unwrap();
        std::fs::write(links.join("2"), "DNS=fd00:a::1\n").unwrap(); // wlo1
        std::fs::write(links.join("3"), "DNS=2001:db8:b::53\n").unwrap(); // eth0
        let conf = "nameserver 2001:db8::2\n".to_string();
        let got = lists_in(&run, &[Some(2), Some(3), None], &[conf]);
        std::fs::remove_dir_all(&run).unwrap();
        let want = vec![vec![a("fd00:a::1"), a("2001:db8::2")], vec![a("2001:db8:b::53"), a("2001:db8::2")], vec![a("2001:db8::2")]];
        assert_eq!(got, want, "wlo1, eth0, a path without a link list");
    }
}
