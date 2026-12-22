//! Task 0224: the two-failure rule of the DNS memory, per server class.

use super::dns::DnsMemory;
use crate::model::DnsClass::{Provider, Public, Router};
use crate::model::{DnsClass, IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Sample};

/// (case, DNS queries in order as (class, answered), `dns_used` of the router queries, the path
/// counts a DNS failure).
type MemoryRow<'a> = (&'a str, &'a [(Option<DnsClass>, bool)], Option<bool>, bool);

/// A provider query is used; a public one is not; a router one is `used` (review r2 f4).
fn query(class: Option<DnsClass>, ok: bool, router_used: Option<bool>) -> Sample {
    let mut s = sample(class, ok);
    s.dns_used = match class {
        Some(Router) => router_used,
        Some(Provider) => Some(true),
        Some(Public) => Some(false),
        None => None,
    };
    s
}

fn sample(class: Option<DnsClass>, ok: bool) -> Sample {
    Sample {
        v6: Default::default(),
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        link: Some(LinkState { carrier: true, ..LinkState::default() }),
        gw: None,
        isp: None,
        net: MultiResult::default(),
        tcp: None,
        dns: Some(if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("dns_servfail") }),
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: PathState::Ok,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: None,
        freq_mhz: None,
        dns_class: class,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    }
}

/// Rows: (case, the DNS queries in time order as (class, answered), the path state counts a DNS
/// failure after the last query).
#[test]
fn a_class_that_fails_twice_in_a_row_counts_while_other_classes_answer() {
    let (r, p, u) = (Some(Router), Some(Provider), Some(Public));
    let rows: [MemoryRow<'_>; 17] = [
        ("s1 provider outage", &[(r, false), (p, false), (u, true), (r, false), (p, false)], Some(true), true),
        (
            "s1 holds while the public server answers",
            &[(r, false), (p, false), (u, true), (r, false), (p, false), (u, true)],
            Some(true),
            true,
        ),
        ("s2 router hangs", &[(r, false), (p, true), (u, true), (r, false)], Some(true), true),
        ("s2 holds while the others answer", &[(r, false), (p, true), (u, true), (r, false), (p, true), (u, true)], Some(true), true),
        (
            "s2 ends when the router answers",
            &[(r, false), (p, true), (u, true), (r, false), (p, true), (u, true), (r, true)],
            Some(true),
            false,
        ),
        ("s5 one public refusal", &[(u, false), (r, true), (p, true), (u, true)], Some(true), false),
        ("s5 the refusal is the last query", &[(r, true), (p, true), (u, false)], Some(true), false),
        ("two failures in a row of two classes: the old rule", &[(r, false), (p, false)], Some(true), true),
        // Review r1 f1: the host does not use a public server; it is for comparison only.
        ("f1 public fails, router answers", &[(r, true), (u, false), (r, true), (u, false), (r, true), (u, false)], Some(true), false),
        ("f1 public fails twice in a row", &[(u, false), (u, false)], Some(true), false),
        ("f1 the provider fails beside the public server", &[(p, false), (u, false), (p, false)], Some(true), true),
        ("old session: two in a row", &[(None, false), (None, false)], Some(true), true),
        ("old session: one", &[(None, true), (None, false)], Some(true), false),
        ("old session: an answer resets", &[(None, false), (None, false), (None, true)], Some(true), false),
        // Review r2 f4: a gateway that the lease does not name is for comparison only.
        ("unlisted gateway REFUSED, provider answers", &[(r, false), (p, true), (r, false)], Some(false), false),
        ("unlisted gateway REFUSED twice in a row", &[(r, false), (r, false)], Some(false), false),
        // Review r2 f5: a router query of a session before `dns_used` is no evidence.
        ("router query without dns_used", &[(r, false), (r, false)], None, false),
    ];
    for (name, queries, router_used, want) in rows {
        let mut m = DnsMemory::default();
        for (class, ok) in queries {
            m.record(&query(*class, *ok, router_used), false);
        }
        assert_eq!(m.for_state().is_some_and(|d| !d.ok), want, "{name}");
    }
}

/// One query with the internet down (`net` and TCP fail) or up.
fn with_internet(class: Option<DnsClass>, ok: bool, internet: bool) -> Sample {
    let mut s = sample(class, ok);
    s.net = MultiResult { ok: if internet { 3 } else { 0 }, of: 3, rtt_ms: None, host_ms: None };
    s
}

/// Review r1 f3: DNS failures while the internet is down are no DNS evidence. After the internet
/// recovers, a class that was not asked again keeps no streak: no `dns_down` tail.
#[test]
fn after_an_internet_outage_no_class_streak_is_left() {
    let (r, p, u) = (Some(Router), Some(Provider), Some(Public));
    let mut m = DnsMemory::default();
    for class in [r, p, u, r, p, u] {
        m.record(&with_internet(class, false, false), false);
    }
    m.record(&with_internet(r, true, true), false);
    assert!(!m.for_state().is_some_and(|d| !d.ok), "internet recovers: the first answer ends DNS failure");
    m.record(&with_internet(p, false, true), false);
    assert!(!m.for_state().is_some_and(|d| !d.ok), "one provider failure after the outage is below the rule");
}
