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

/// Review 0489 r1 f1: the router votes are one side against the lease votes, as before task
/// 0489. The router-or-upstream words apply only when the router side wins and no router vote had
/// a provider class that answered.
#[test]
fn the_router_votes_count_together_against_the_lease_votes() {
    let either = "IP probes succeeded, but the router's DNS failed while public DNS servers answered — the router or the provider DNS behind it failed.";
    let router = "IP probes succeeded, but the router's DNS failed while other DNS servers answered — check the router.";
    let answered = || router_ep(ClassTally { ok: 3, fail: 0 });
    let unasked = || router_ep(ClassTally::default());
    let lease = || dns_ep(Some(NetworkCause::DnsProvider), Attribution::Network);
    let rows = [
        (
            "2 answered + 2 unasked router votes beat 3 lease votes",
            vec![answered(), answered(), unasked(), unasked(), lease(), lease(), lease()],
            "dns_router",
            router,
        ),
        ("2 unasked router votes beat 1 lease vote", vec![unasked(), unasked(), lease()], "dns_router_or_upstream", either),
        ("a tie: the router side first", vec![lease(), unasked()], "dns_router_or_upstream", either),
    ];
    for (name, episodes, code, text) in rows {
        let h = headline(&two_paths(episodes), None);
        assert_eq!((h.code, h.text.as_str()), (code, text), "{name}");
    }
}

/// A `dns_provider` episode of the router relay: the relay answered SERVFAIL, no provider class
/// was asked, public 3 of 3 answered (`a_dns_provider_relay`).
fn relay_ep() -> Episode {
    let mut e = dns_ep(Some(NetworkCause::DnsProvider), Attribution::Network);
    e.finding.dns_classes = Some(DnsClassCounts {
        router: ClassTally { ok: 0, fail: 3 },
        provider: ClassTally::default(),
        public: ClassTally { ok: 3, fail: 0 },
    });
    e
}

/// Review 0489 r1 f3: the relay SERVFAIL case keeps its precise words: the lease names only the
/// router, so "the assigned DNS servers failed" is not what the analyzer saw.
#[test]
fn the_relay_servfail_headline_names_the_dns_behind_the_router() {
    let relay = "IP probes succeeded, but the router's DNS relay answered SERVFAIL while public DNS servers answered — the provider DNS behind the router failed.";
    let lease = "IP probes succeeded, but the assigned DNS servers (from the DHCP lease) failed while public DNS servers answered.";
    let lease_ep = || dns_ep(Some(NetworkCause::DnsProvider), Attribution::Network);
    let rows = [
        ("relay only", vec![relay_ep()], "dns_provider_relay", relay),
        ("a lease vote among relay votes", vec![relay_ep(), relay_ep(), lease_ep()], "dns_provider", lease),
    ];
    for (name, episodes, code, text) in rows {
        let h = headline(&two_paths(episodes), None);
        assert_eq!((h.code, h.text.as_str()), (code, text), "{name}");
    }
}
