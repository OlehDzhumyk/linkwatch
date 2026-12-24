//! The DNS servers that a path probes.

use crate::model::as_v4;
use crate::probe::dns_set::ResolverSet;
use std::collections::BTreeSet;
use std::io;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;

// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "resolvers/sys_other.rs"]
mod sys;
pub(crate) use sys::{link_file, resolv_confs};

/// A read of a file that a host can be without. Only "not found" is None: a refused or damaged file stays an error.
#[cfg(any(target_os = "linux", test))]
fn if_exists(read: io::Result<String>) -> io::Result<Option<String>> {
    match read {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        read => read.map(Some),
    }
}

/// The port that every DNS probe asks.
const DNS_PORT: u16 = 53;

/// The state files of one link, and the key of its servers: networkd, then resolved.
const LINK_FILES: [(&str, &str); 2] = [("netif/links", "DNS="), ("resolve/netif", "SERVERS=")];

/// The resolver set of the paths `ifaces` (task 0224). Provider servers: the first list that
/// is not empty of
/// 1. the per-link servers of the links `ifaces` (state files of systemd-networkd and
///    systemd-resolved): the servers that every link with a list has, else all of them
///    ([`shared`]);
/// 2. the global list of [`resolv_conf_servers`].
///
/// Public servers: `public` (`[targets] dns_servers`, else the defaults of the config). The
/// gateway is never a provider or public server of its path: it is the router class
/// ([`ResolverSet::classes`]), asked only while it answers on port 53.
///
/// Known limits: a provider server that only one link reaches (VPN, per-link resolver, paths on
/// different networks) gives `DnsDown` on the other paths when it is asked, and that can name a
/// path. The set is IPv4: the server of a probe is stored in `ProbeResult.server` (ADR 0012 rule
/// 2); the config check refuses an IPv6 entry of `[targets] dns_servers`.
pub fn for_paths<'a>(ifaces: impl IntoIterator<Item = &'a str>, public: &[IpAddr]) -> ResolverSet {
    let (public, dropped) = v4_only(public);
    // Once per change of the count, not once per DNS round (task 0542).
    static LAST_DROPPED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    if LAST_DROPPED.swap(dropped, std::sync::atomic::Ordering::Relaxed) != dropped && dropped > 0 {
        // The count only: an address in a log line can be the home's own (ADR 0012, task 0228).
        tracing::warn!(dropped, "IPv6 DNS servers are left out of the DNS probe set: it asks IPv4 servers only (ADR 0012 rule 2)");
    }
    let links: Vec<Option<u32>> = ifaces.into_iter().map(|i| crate::link::ifindex_sysfs(i).known()).collect();
    ResolverSet::new(provider_in(Path::new("/run/systemd"), &links, resolv_conf_servers), public)
}

/// The IPv4 entries of `servers`, and how many IPv6 entries were left out (arch 15 f5).
fn v4_only(servers: &[IpAddr]) -> (Vec<Ipv4Addr>, usize) {
    let v4: Vec<Ipv4Addr> = servers.iter().copied().filter_map(as_v4).collect();
    let dropped = servers.len() - v4.len();
    (v4, dropped)
}

/// The DNS servers of the host and of the config that the IPv4 set of [`for_paths`] leaves out (task 0667).
/// Two counts, and never an address: the caller stores them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftOut {
    /// Different IPv6 servers on port 53.
    pub ipv6: u32,
    /// Different servers with another port, IPv4 and IPv6.
    pub other_port: u32,
}

/// Counts the servers that are left out, for the paths `ifaces` and the list `public` of the config. None:
/// there is no file with DNS servers (or, on this system, linkwatch does not read them), so a 0 would be
/// wrong. An error: one file exists and cannot be read, so each count can be too small. Reads files: not for
/// the tick.
pub fn left_out<'a>(ifaces: impl IntoIterator<Item = &'a str>, public: &[IpAddr]) -> io::Result<Option<LeftOut>> {
    let links: Vec<u32> = ifaces.into_iter().filter_map(|i| crate::link::ifindex_sysfs(i).known()).collect();
    let link_text = |dir: &str, index| sys::link_file_read(Path::new("/run/systemd"), dir, index);
    left_out_in(link_text, &links, &sys::resolv_confs_read()?, public)
}

/// [`left_out`] with the state files that `link_text` reads (directory, link), the links `ifindexes` and the
/// texts `confs`.
fn left_out_in(
    link_text: impl Fn(&str, u32) -> io::Result<Option<String>>,
    ifindexes: &[u32],
    confs: &[String],
    public: &[IpAddr],
) -> io::Result<Option<LeftOut>> {
    let mut read = !confs.is_empty();
    let mut servers: BTreeSet<(IpAddr, u16)> = confs.iter().flat_map(|t| name_servers(t)).filter_map(server_entry).collect();
    for index in ifindexes {
        for (dir, key) in LINK_FILES {
            let Some(text) = link_text(dir, *index)? else { continue };
            read = true;
            servers.extend(list_entries(&text, key).filter_map(server_entry));
        }
    }
    servers.extend(public.iter().filter(|a| as_v4(**a).is_none()).map(|a| (*a, DNS_PORT)));
    let count = |test: fn(&(IpAddr, u16)) -> bool| u32::try_from(servers.iter().filter(|s| test(s)).count()).unwrap_or(u32::MAX);
    let left_out = LeftOut { ipv6: count(|(a, port)| *port == DNS_PORT && a.is_ipv6()), other_port: count(|(_, port)| *port != DNS_PORT) };
    Ok(read.then_some(left_out))
}

/// Address and port of a server entry: `address[:port][%iface][#name]`, an IPv6 address with a port in
/// brackets. None: no address, or a loopback address (the stub of the host).
fn server_entry(entry: &str) -> Option<(IpAddr, u16)> {
    let entry = entry.split(['#', '%']).next()?;
    let (addr, port) = match entry.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or((rest, ""), |(a, p)| (a, p.trim_start_matches(':'))),
        // More than one colon is an IPv6 address without a port.
        None if entry.matches(':').count() == 1 => entry.split_once(':')?,
        None => (entry, ""),
    };
    let addr: IpAddr = addr.parse().ok()?;
    let port = if port.is_empty() { DNS_PORT } else { port.parse().ok()? };
    (!addr.is_loopback()).then_some((addr, port))
}

/// The provider servers of the links `ifindexes` (`None`: index not known) below `run_systemd`.
fn provider_in(run_systemd: &Path, ifindexes: &[Option<u32>], global: impl FnOnce() -> Vec<Ipv4Addr>) -> Vec<Ipv4Addr> {
    let per_link = || shared(ifindexes.iter().map(|i| i.map_or_else(Vec::new, |i| per_link_in(run_systemd, i))));
    provider(per_link, global)
}

/// The per-link servers, else the global ones. A dead server among working ones of one class
/// fails every other round of that class only, which `DNS_FAILS_TO_COUNT` (2 in a row) hides.
fn provider(per_link: impl FnOnce() -> Vec<Ipv4Addr>, global: impl FnOnce() -> Vec<Ipv4Addr>) -> Vec<Ipv4Addr> {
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
    for (dir, key) in LINK_FILES {
        let Some(text) = link_file(run_systemd, dir, ifindex) else { continue };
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
    list_entries(text, key)
        .filter_map(|entry| {
            let addr = entry.split(['#', '%']).next()?;
            addr.strip_suffix(":53").unwrap_or(addr).parse::<Ipv4Addr>().ok()
        })
        .filter(|a| !a.is_loopback())
        .collect()
}

/// The entries of the lines that start with `key`.
fn list_entries<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> {
    text.lines().filter_map(move |l| l.strip_prefix(key)).flat_map(str::split_whitespace)
}

/// The entries of the `nameserver` lines of a `resolv.conf` text.
fn name_servers(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter_map(|l| {
        let mut it = l.split_whitespace();
        (it.next() == Some("nameserver")).then(|| it.next()).flatten()
    })
}

/// IPv4 name servers from `/etc/resolv.conf`, plus the upstream servers of
/// systemd-resolved from `/run/systemd/resolve/resolv.conf`. Loopback
/// addresses (the 127.0.0.53 stub) are skipped. Order kept, duplicates removed.
pub fn resolv_conf_servers() -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    for a in resolv_confs().iter().flat_map(|t| parse_resolv_conf(t)) {
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

fn parse_resolv_conf(text: &str) -> Vec<Ipv4Addr> {
    name_servers(text).filter_map(|s| s.parse::<Ipv4Addr>().ok()).filter(|a| !a.is_loopback()).collect()
}

#[cfg(test)]
#[path = "resolvers_tests.rs"]
mod fs_c07;

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(last: u8) -> Ipv4Addr {
        Ipv4Addr::new(192, 0, 2, last)
    }

    /// Arch 15 f5: an IPv6 entry is counted when it is left out, so the caller can warn.
    #[test]
    fn ipv6_servers_are_counted_when_left_out() {
        let v6: IpAddr = "2001:db8::53".parse().unwrap();
        assert_eq!(v4_only(&[ip(1).into(), v6, ip(2).into()]), (vec![ip(1), ip(2)], 1));
        assert_eq!(v4_only(&[ip(1).into()]), (vec![ip(1)], 0));
    }

    #[test]
    fn resolv_conf_skips_stub_and_junk() {
        let t =
            "# comment\nnameserver 127.0.0.53\nnameserver 192.168.0.1\nnameserver ::1\nnameserver\nsearch lan\nnameserver 1.1.1.1 extra\n";
        assert_eq!(parse_resolv_conf(t), vec![Ipv4Addr::new(192, 168, 0, 1), Ipv4Addr::new(1, 1, 1, 1)]);
    }

    #[test]
    fn provider_servers_come_from_the_link_then_the_global_list() {
        let (link, global) = (vec![ip(2)], vec![ip(4)]);
        // (per link, global, result)
        let cases = [
            (link.clone(), global.clone(), link),
            (Vec::new(), global.clone(), global),
            // Only a local stub: no provider server.
            (Vec::new(), Vec::new(), Vec::new()),
        ];
        let got: Vec<_> = cases.iter().map(|(l, g, _)| provider(|| l.clone(), || g.clone())).collect();
        assert_eq!(got, cases.map(|c| c.2));
    }

    /// Task 0303: the servers of two links, as `for_paths` reads them from the systemd files.
    /// Rows: (servers of link 2, servers of link 3, the provider servers of every path).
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
            let got = provider_in(&run, &[Some(2), Some(3), None], || vec![global]);
            std::fs::remove_dir_all(&run).unwrap();
            assert_eq!(got, want, "links {l2:?} and {l3:?}");
        }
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

    /// Task 0667 (A12): the servers that the IPv4 set does not ask, each one once, over all files.
    #[test]
    fn the_servers_that_are_left_out_are_counted_once_each() {
        let networkd = "DNS=192.0.2.1 2001:db8::1 fe80::1%wlo1 192.0.2.2:5353#dns.example\n";
        let resolved = "SERVERS=127.0.0.53 [2001:db8::1]:53%wlo1 [2001:db8::2]:853#dns.example 192.0.2.2:53 192.0.2.9:x junk\n";
        let link_text = |dir: &str, index| {
            let text = if dir == "netif/links" { networkd } else { resolved };
            Ok((index == 2).then(|| text.to_string()))
        };
        let conf = "nameserver 127.0.0.53\nnameserver ::1\nnameserver 2001:db8::3\nnameserver 192.0.2.1\n".to_string();
        let public: [IpAddr; 2] = [ip(8).into(), "2001:db8::4".parse().unwrap()];
        let all = left_out_in(link_text, &[2, 3], std::slice::from_ref(&conf), &public).unwrap();
        let only_v4 = left_out_in(link_text, &[], &["nameserver 192.0.2.1\n".into()], &[]).unwrap();
        // No file of the host: the entry of the config alone is no answer.
        let nothing = left_out_in(link_text, &[3], &[], &public).unwrap();
        // One of the two files of the link is refused: the counts of the other one would look complete.
        let refused = |dir: &str, _| match dir {
            "netif/links" => Ok(Some(networkd.to_string())),
            _ => if_exists(Err(io::ErrorKind::PermissionDenied.into())),
        };
        let half = left_out_in(refused, &[2], &[conf], &public);
        assert_eq!(half.map_err(|e| e.kind()), Err(io::ErrorKind::PermissionDenied));
        assert_eq!(if_exists(Err(io::ErrorKind::NotFound.into())).unwrap(), None);
        // IPv6: ::1 of the link, the link-local one, ::3 of the file, ::4 of the config. Port: .2:5353 and [::2]:853.
        assert_eq!(all, Some(LeftOut { ipv6: 4, other_port: 2 }));
        assert_eq!(only_v4, Some(LeftOut { ipv6: 0, other_port: 0 }));
        assert_eq!(nothing, None);
    }
}
