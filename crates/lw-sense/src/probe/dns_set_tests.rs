//! Task 0224: the resolver set of a path, its rotation and the router try.

use super::*;
use crate::model::DnsClass::{Provider, Public, Router};

fn ip(last: u8) -> Ipv4Addr {
    Ipv4Addr::new(192, 0, 2, last)
}

const GW: u8 = 1;

/// The pick of a set whose lease does not name the gateway: only the provider is used.
fn pick(class: DnsClass, last: u8) -> Option<Pick> {
    Some(Pick { class, server: ip(last), used: class == Provider })
}

/// The query rate stays one per path per DNS slot, as on master: the set only chooses which
/// server the one query asks. The classes go in turn, then the servers of a class.
#[test]
fn one_query_per_slot_with_the_classes_in_turn() {
    let set = ResolverSet::new(vec![ip(10), ip(11)], vec![ip(20)]);
    let got: Vec<_> = (0..6).map(|r| set.pick(Some(ip(GW)), r)).collect();
    let want = [pick(Router, GW), pick(Provider, 10), pick(Public, 20), pick(Router, GW), pick(Provider, 11), pick(Public, 20)];
    assert_eq!(got, want);
    // Every slot has exactly one query, whatever the set; no server and no router: none.
    let sets = [
        (Some(ip(GW)), ResolverSet::new(vec![], vec![])),
        (None, ResolverSet::new(vec![ip(10)], vec![])),
        (None, ResolverSet::new(vec![], vec![ip(20), ip(21)])),
        (Some(ip(GW)), ResolverSet::new(vec![ip(10), ip(11), ip(12)], vec![ip(20)])),
    ];
    for (gw, set) in sets {
        assert!((0..60).all(|r| set.pick(gw, r).is_some()), "{gw:?} {set:?}");
    }
    assert!((0..6).all(|r| ResolverSet::new(vec![], vec![]).pick(None, r).is_none()));
}

/// The class of an address comes from the set: the gateway is the router, a lease server the
/// provider, a configured or default server public. A server is in one class only.
#[test]
fn the_class_of_an_address_comes_from_the_resolver_set() {
    // The lease names the gateway (a home router): router class only, no provider twin.
    let set = ResolverSet::new(vec![ip(GW), ip(10)], vec![ip(20), ip(10), ip(GW)]);
    assert_eq!(set.classes(Some(ip(GW))), vec![(Router, vec![ip(GW)]), (Provider, vec![ip(10)]), (Public, vec![ip(20)])]);
    // A path without a gateway: the address is a lease server only.
    assert_eq!(set.classes(None), vec![(Provider, vec![ip(GW), ip(10)]), (Public, vec![ip(20)])]);
    assert!(set.in_lease(ip(GW)));
    // Review r1 f1: the host uses the lease servers only; a router that the lease names is used.
    assert_eq!(set.pick(Some(ip(GW)), 0), Some(Pick { class: Router, server: ip(GW), used: true }));
    assert_eq!(set.pick(Some(ip(GW)), 2), Some(Pick { class: Public, server: ip(20), used: false }));
}

/// The gateway is a router resolver when the lease names it or when it answered once on port 53.
/// A try counts only while the gateway answers ICMP: a gateway that is down proves nothing.
#[test]
fn a_gateway_that_never_answers_on_port_53_leaves_the_set() {
    let set = ResolverSet::new(vec![ip(10)], vec![ip(20)]);
    let gw = Some(ip(GW));
    let mut r = RouterDns::default();
    assert!(!r.confirmed(ip(GW), &set));
    r.note(ip(GW), Some(DnsAnswer::Timeout), false);
    assert_eq!(r.router_of(gw, &set), gw, "a try while the gateway is down does not count");
    for _ in 0..ROUTER_DNS_TRIES {
        assert_eq!(r.router_of(gw, &set), gw);
        r.note(ip(GW), None, true);
    }
    assert_eq!(r.router_of(gw, &set), None, "silent on port 53: no router class");
    assert_eq!(r.router_of(None, &set), None, "no gateway: no router class");

    // Any reply confirms it, also SERVFAIL; later timeouts do not remove it (scenario 2).
    let mut r = RouterDns::default();
    r.note(ip(GW), Some(DnsAnswer::Servfail), true);
    assert!(r.confirmed(ip(GW), &set));
    for _ in 0..ROUTER_DNS_TRIES + 2 {
        r.note(ip(GW), Some(DnsAnswer::Timeout), true);
    }
    assert_eq!(r.router_of(gw, &set), gw);

    // The lease names the gateway: confirmed without a try.
    let lease = ResolverSet::new(vec![ip(GW)], vec![ip(20)]);
    assert!(RouterDns::default().confirmed(ip(GW), &lease));
}
