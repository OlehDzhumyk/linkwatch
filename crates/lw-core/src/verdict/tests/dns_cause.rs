//! Task 0224: the `dns` headline names the failing DNS server class.

use super::*;
use crate::analyze::attribution::NetworkCause;

fn dns_ep(cause: Option<NetworkCause>, attribution: Attribution) -> Episode {
    let mut e = net_ep(Verdict::Dns, 60);
    e.finding.network_causes = cause.into_iter().collect();
    e.finding.attribution = attribution;
    e
}

fn two_paths(episodes: Vec<Episode>) -> Report {
    let n = u32::try_from(episodes.len()).unwrap();
    report(vec![iface(IfaceRole::Wifi, None), iface(IfaceRole::Ethernet, None)], episodes, n, 0)
}

#[test]
fn the_dns_headline_names_the_failing_server_class() {
    use Attribution::{Network, ObserverLikely};
    use NetworkCause::{DnsAll, DnsProvider, DnsRouter};
    let router = "IP probes succeeded, but the router's DNS failed while other DNS servers answered — check the router.";
    let provider = "IP probes succeeded, but the provider's DNS servers failed while public DNS servers answered.";
    let all = "IP probes succeeded, but every DNS server failed — DNS traffic may be blocked on the way.";
    let plain = "IP probes succeeded, but DNS name resolution failed.";
    // (case, DNS causes of the episodes, code, text)
    let rows: [(&str, Vec<Episode>, &str, &str); 7] = [
        ("s2 router relay", vec![dns_ep(Some(DnsRouter), Network)], "dns_router", router),
        ("s1 provider", vec![dns_ep(Some(DnsProvider), Network)], "dns_provider", provider),
        ("every class", vec![dns_ep(Some(DnsAll), Network)], "dns_all", all),
        ("a session before task 0224", vec![dns_ep(None, Network)], "dns", plain),
        ("a tie: the router first", vec![dns_ep(Some(DnsProvider), Network), dns_ep(Some(DnsRouter), Network)], "dns_router", router),
        (
            "the most frequent cause",
            vec![dns_ep(Some(DnsRouter), Network), dns_ep(Some(DnsProvider), Network), dns_ep(Some(DnsProvider), Network)],
            "dns_provider",
            provider,
        ),
        (
            "an observer episode does not name the cause",
            vec![dns_ep(Some(DnsRouter), Network), dns_ep(Some(DnsAll), ObserverLikely), dns_ep(Some(DnsAll), ObserverLikely)],
            "dns_router",
            router,
        ),
    ];
    for (name, episodes, code, text) in rows {
        let h = headline(&two_paths(episodes), None);
        assert_eq!(h.verdict, Some(Verdict::Dns), "{name}");
        assert_eq!((h.code, h.text.as_str()), (code, text), "{name}");
    }
}
