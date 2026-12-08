//! Task 0224: the DNS cause of a `dns_down` incident, from the answers per server class.

use super::*;
use crate::model::{ClassTally, DnsClassCounts};

/// (case, router, router SERVFAIL replies, provider, public, TCP answers, DNS cause).
type CauseRow = (&'static str, ClassTally, u32, ClassTally, ClassTally, u32, Option<NetworkCause>);

fn t(ok: u32, fail: u32) -> ClassTally {
    ClassTally { ok, fail }
}

fn dns_facts((router, router_servfail): (ClassTally, u32), provider: ClassTally, public: ClassTally, tcp_ok: u32) -> IncidentFacts {
    let mut f = both_out(eth(30));
    f.dns = Some(DnsFacts { classes: DnsClassCounts { router, provider, public }, router_servfail, tcp_ok });
    f
}

fn dns_cause(f: &IncidentFacts) -> Option<NetworkCause> {
    let r = attribute(f);
    r.network_causes.into_iter().find(|c| matches!(c, NetworkCause::DnsRouter | NetworkCause::DnsProvider | NetworkCause::DnsAll))
}

/// Rows: (case, router, provider, public, TCP answers, cause). A class without queries is
/// unknown, never good.
#[test]
fn the_failing_class_names_the_dns_cause() {
    use NetworkCause::{DnsAll, DnsProvider, DnsRouter};
    let none = t(0, 0);
    let rows: [CauseRow; 15] = [
        ("s1 provider outage, the router relays it", t(0, 3), 0, t(0, 3), t(3, 0), 5, Some(DnsProvider)),
        ("s2 router relay hangs", t(0, 3), 0, t(3, 0), t(3, 0), 5, Some(DnsRouter)),
        ("router fails, no provider class, public answers", t(0, 3), 0, none, t(3, 0), 5, Some(DnsRouter)),
        ("every class fails, TCP answers", t(0, 2), 0, t(0, 2), t(0, 2), 5, Some(DnsAll)),
        ("every class fails, the router answers first in the tail", t(1, 2), 0, t(0, 2), t(0, 2), 5, Some(DnsAll)),
        ("every class fails, no TCP answer", t(0, 2), 0, t(0, 2), t(0, 2), 0, None),
        ("only one class measured", t(0, 4), 0, none, none, 5, None),
        ("provider fails, public unknown", none, 0, t(0, 4), none, 5, None),
        ("s5 one public refusal", t(3, 0), 0, t(3, 0), t(2, 1), 5, None),
        ("one router failure only", t(0, 1), 0, t(2, 0), t(2, 0), 5, None),
        ("old session: no class", none, 0, none, none, 5, None),
        // Review r1 f4: without a provider class, a router SERVFAIL is its upstream failing.
        ("no provider class, router SERVFAIL, public answers", t(0, 3), 3, none, t(3, 0), 5, Some(DnsProvider)),
        // Review r2 f3: a SERVFAIL majority is the upstream; a timeout majority is the router.
        ("no provider class, router timeout, SERVFAIL, SERVFAIL", t(0, 3), 2, none, t(3, 0), 5, Some(DnsProvider)),
        ("no provider class, router timeout, timeout, SERVFAIL", t(0, 3), 1, none, t(3, 0), 5, Some(DnsRouter)),
        ("provider class answers, router SERVFAIL", t(0, 3), 3, t(3, 0), t(3, 0), 5, Some(DnsRouter)),
    ];
    for (name, router, servfail, provider, public, tcp_ok, want) in rows {
        assert_eq!(dns_cause(&dns_facts((router, servfail), provider, public, tcp_ok)), want, "{name}");
    }
    // s4: a lower layer failed, so the stage gives no DNS facts and no DNS cause.
    assert_eq!(dns_cause(&both_out(eth(30))), None, "s4");
}

/// The finding keeps the counts per class for the support pack, and says them in its evidence.
#[test]
fn the_finding_keeps_the_counts_per_class() {
    let f = dns_facts((t(0, 3), 0), t(0, 3), t(3, 0), 5);
    let r = attribute(&f);
    assert_eq!(r.dns_classes, f.dns.map(|d| d.classes));
    assert!(r.evidence.iter().any(|e| e.msg.code == "a_dns_provider"), "{:?}", r.evidence);
    assert_eq!(attribute(&both_out(eth(30))).dns_classes, None, "no DNS facts: no counts (golden files unchanged)");
}
