//! Task 0224: the two-failure rule of the DNS memory, per server class.

use super::dns::DnsMemory;
use crate::model::DnsClass::{Provider, Public, Router};
use crate::model::{DnsClass, IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Sample};

/// (case, DNS queries in order as (class, answered), the path counts a DNS failure).
type MemoryRow<'a> = (&'a str, &'a [(Option<DnsClass>, bool)], bool);

fn sample(class: Option<DnsClass>, ok: bool) -> Sample {
    Sample {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        link: LinkState { carrier: true, ..LinkState::default() },
        gw: None,
        isp: None,
        net: MultiResult::default(),
        tcp: None,
        dns: Some(if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("dns_servfail") }),
        rx_delta: 0,
        tx_delta: 0,
        state: PathState::Ok,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: None,
        dns_class: class,
        dns_answer: None,
        pkt_delta: None,
    }
}

/// Rows: (case, the DNS queries in time order as (class, answered), the path state counts a DNS
/// failure after the last query).
#[test]
fn a_class_that_fails_twice_in_a_row_counts_while_other_classes_answer() {
    let (r, p, u) = (Some(Router), Some(Provider), Some(Public));
    let rows: [MemoryRow<'_>; 11] = [
        ("s1 provider outage", &[(r, false), (p, false), (u, true), (r, false), (p, false)], true),
        ("s1 holds while the public server answers", &[(r, false), (p, false), (u, true), (r, false), (p, false), (u, true)], true),
        ("s2 router hangs", &[(r, false), (p, true), (u, true), (r, false)], true),
        ("s2 holds while the others answer", &[(r, false), (p, true), (u, true), (r, false), (p, true), (u, true)], true),
        ("s2 ends when the router answers", &[(r, false), (p, true), (u, true), (r, false), (p, true), (u, true), (r, true)], false),
        ("s5 one public refusal", &[(u, false), (r, true), (p, true), (u, true)], false),
        ("s5 the refusal is the last query", &[(r, true), (p, true), (u, false)], false),
        ("two failures in a row of two classes: the old rule", &[(r, false), (p, false)], true),
        ("old session: two in a row", &[(None, false), (None, false)], true),
        ("old session: one", &[(None, true), (None, false)], false),
        ("old session: an answer resets", &[(None, false), (None, false), (None, true)], false),
    ];
    for (name, queries, want) in rows {
        let mut m = DnsMemory::default();
        for (class, ok) in queries {
            m.record(&sample(*class, *ok), false);
        }
        assert_eq!(m.for_state().is_some_and(|d| !d.ok), want, "{name}");
    }
}
