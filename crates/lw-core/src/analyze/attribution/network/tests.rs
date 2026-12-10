//! Task 0489 (release quality review, should 1): the words of the DNS cause.

use super::*;
use crate::model::{ClassTally, DnsClassCounts};

fn t(ok: u32, fail: u32) -> ClassTally {
    ClassTally { ok, fail }
}

fn facts(router: ClassTally, provider: ClassTally, public: ClassTally) -> DnsFacts {
    DnsFacts { classes: DnsClassCounts { router, provider, public }, router_servfail: 0, tcp_ok: 5 }
}

/// The router timed out and no provider class was asked (the lease names only the gateway): the
/// line names the router or the provider DNS behind it. The provider class holds the lease
/// servers, and a lease can name a public resolver: no line calls them "the provider's".
#[test]
fn the_dns_cause_line_blames_no_one_it_cannot_see() {
    let rows = [
        ("router timeout, no provider class", facts(t(0, 4), t(0, 0), t(3, 0)), NetworkCause::DnsRouter, "a_dns_router_or_upstream"),
        ("router timeout, the provider class answers", facts(t(0, 4), t(3, 0), t(3, 0)), NetworkCause::DnsRouter, "a_dns_router"),
        ("the lease servers fail", facts(t(0, 0), t(0, 4), t(3, 0)), NetworkCause::DnsProvider, "a_dns_provider"),
    ];
    for (name, f, cause, code) in rows {
        let (c, m) = dns_cause(&f).unwrap_or_else(|| panic!("{name}: no cause"));
        assert_eq!((c, m.code.as_str()), (cause, code), "{name}");
        assert!(!m.text.contains("provider's DNS servers"), "{name}: {}", m.text);
    }
    let (_, m) = dns_cause(&facts(t(0, 4), t(0, 0), t(3, 0))).unwrap();
    assert!(m.text.contains("the router or the provider DNS behind it"), "{}", m.text);
}

/// Review 0489 r1 f2: an empty provider tally is not proof that the lease names no other DNS
/// server (a class that never answered is removed from the facts; a window can hold no provider
/// slot). The line says only what was counted.
#[test]
fn the_router_or_upstream_line_says_only_what_was_counted() {
    let (_, m) = dns_cause(&facts(t(0, 4), t(0, 0), t(3, 0))).unwrap();
    assert!(!m.text.contains("names no other"), "{}", m.text);
    assert!(m.text.contains("no answer from another assigned DNS server was counted"), "{}", m.text);
}

/// Review 0489 r1 f5: the lease class is "assigned", not "provider", in the counts of every DNS
/// line. "The provider DNS behind it" (the relay upstream) stays.
#[test]
fn the_dns_lines_call_the_lease_class_assigned() {
    let relay = DnsFacts { router_servfail: 3, ..facts(t(0, 3), t(0, 0), t(3, 0)) };
    let rows = [
        ("a_dns_router", facts(t(0, 4), t(3, 0), t(3, 0))),
        ("a_dns_all", facts(t(0, 4), t(0, 4), t(0, 4))),
        ("a_dns_provider_relay", relay),
    ];
    for (code, f) in rows {
        let (_, m) = dns_cause(&f).unwrap_or_else(|| panic!("{code}: no cause"));
        assert_eq!(m.code, code);
        assert!(!m.text.contains("(provider ") && !m.text.contains(", provider "), "{code}: {}", m.text);
        assert!(m.text.contains("assigned "), "{code}: {}", m.text);
    }
}
