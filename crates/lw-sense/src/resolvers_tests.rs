//! C7 of docs/FAILURE-SCENARIOS.md: a local stub resolver answers from its cache, so the DNS
//! probe asks the servers behind it, not 127.0.0.53.

use super::*;
use std::collections::BTreeSet;

/// Every server that the DNS rounds of one path ask, with the link file `link` (`DNS=` of
/// systemd-networkd) and the `resolv.conf` text `global`.
fn asked(link: &str, global: &str, public: Ipv4Addr) -> BTreeSet<Ipv4Addr> {
    let run = std::env::temp_dir().join(format!("lw-sense-c07-{}", uuid::Uuid::new_v4()));
    let links = run.join("netif/links");
    std::fs::create_dir_all(&links).unwrap();
    std::fs::write(links.join("2"), format!("DNS={link}\n")).unwrap();
    let provider = provider_in(&run, &[Some(2)], || parse_resolv_conf(global));
    std::fs::remove_dir_all(&run).unwrap();
    let set = ResolverSet::new(provider, vec![public]);
    (0..8).filter_map(|round| set.pick(None, round)).map(|p| p.server).collect()
}

#[test]
fn fs_c07_the_dns_probe_asks_the_real_resolver_and_never_the_stub() {
    let (real, public) = (Ipv4Addr::new(192, 0, 2, 1), Ipv4Addr::new(192, 0, 2, 20));
    let stub = "nameserver 127.0.0.53\n";
    let both = "nameserver 127.0.0.53\nnameserver 192.0.2.1\n";
    // (case, DNS of the link, resolv.conf, servers asked)
    let rows = [
        ("stub and a real server in resolv.conf", "", both, vec![real, public]),
        ("only the stub", "", stub, vec![public]),
        ("stub and a real server of the link", "127.0.0.53 192.0.2.1", "", vec![real, public]),
        ("the link names only the stub", "127.0.0.53", both, vec![real, public]),
    ];
    for (case, link, global, want) in rows {
        assert_eq!(asked(link, global, public), want.into_iter().collect::<BTreeSet<_>>(), "{case}");
    }
}
