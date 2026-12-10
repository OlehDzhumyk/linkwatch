//! Task 0224: the `dns` headline names the failing DNS server class.

use super::*;
use crate::analyze::attribution::NetworkCause;
use crate::model::{ClassTally, DnsClassCounts};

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
    let provider = "IP probes succeeded, but the assigned DNS servers (from the DHCP lease) failed while public DNS servers answered.";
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

/// A `dns_router` episode with the DNS queries `provider` of the provider class (router 4 of 4
/// failed, public 3 of 3 answered).
fn router_ep(provider: ClassTally) -> Episode {
    let mut e = dns_ep(Some(NetworkCause::DnsRouter), Attribution::Network);
    e.finding.dns_classes = Some(DnsClassCounts { router: ClassTally { ok: 0, fail: 4 }, provider, public: ClassTally { ok: 3, fail: 0 } });
    e
}

/// Task 0489 (release quality review, should 1): the router timed out and the lease names no
/// provider resolver (only the gateway), so the relay and its upstream cannot be told apart: the
/// headline names the router or the provider DNS behind it, not "check the router". When the
/// provider class answered, the router alone failed.
#[test]
fn the_router_dns_headline_names_the_upstream_when_no_provider_class_was_asked() {
    let either = "IP probes succeeded, but the router's DNS failed while public DNS servers answered — the router or the provider DNS behind it failed.";
    let router = "IP probes succeeded, but the router's DNS failed while other DNS servers answered — check the router.";
    let rows = [
        ("no provider class", vec![router_ep(ClassTally::default())], "dns_router_or_upstream", either),
        ("the provider class answered", vec![router_ep(ClassTally { ok: 3, fail: 0 })], "dns_router", router),
        ("a session before the counts", vec![dns_ep(Some(NetworkCause::DnsRouter), Attribution::Network)], "dns_router", router),
    ];
    for (name, episodes, code, text) in rows {
        let h = headline(&two_paths(episodes), None);
        assert_eq!((h.code, h.text.as_str()), (code, text), "{name}");
    }
}
