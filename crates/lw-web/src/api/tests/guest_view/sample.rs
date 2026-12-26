//! The guest copy of a sample.

use super::*;

/// The last sample of a path: a guest gets no IPv6 address; the flag of a failed DAD stays. The
/// IPv4 address and the gateway become `0.0.0.0` (task 0540 f1): "has an address" stays.
#[test]
fn a_guest_gets_the_last_sample_without_ipv6_addresses() {
    let mut s = crate::demo::sample("wlo1", IfaceRole::Wifi);
    s.link = Some(LinkState { v6: with_v6().v6, ..with_v4() });
    assert_eq!(sample_for(&s, Role::Owner), None, "the owner: as stored");
    let seen = sample_for(&s, Role::View).expect("a copy for a guest");
    let link = seen.link.expect("a read link");
    assert_eq!(link.v6, Link6 { ipv6: None, ipv6_dad_failed: true, gateway6: None });
    let none = std::net::Ipv4Addr::UNSPECIFIED;
    assert_eq!((link.ipv4, link.prefix_len, link.gateway), (Some(none), Some(24), Some(none)));
    s.link = Some(LinkState::default());
    let seen = sample_for(&s, Role::View).and_then(|c| c.link).map_or((None, None), |l| (l.ipv4, l.gateway));
    assert_eq!(seen, (None, None), "no address stays no address");
    (s.link, s.rx_delta) = (None, None);
    let seen = sample_for(&s, Role::View).map(|c| (c.link, c.rx_delta));
    assert!(seen.is_none_or(|s| s == (None, None)), "a link that nobody read stays not read, not \"no link\"");
}

/// Task 0668: a refusal of a probe has a role and no address, so a guest gets it as stored.
#[test]
fn a_guest_gets_the_refusal_of_a_probe() {
    use crate::model::{ProbeRefusal, ProbeResult, RefusedBy};
    let probe = |by| Some(ProbeResult { refused: Some(ProbeRefusal { by, icmp_type: 3, code: 1 }), ..ProbeResult::fail("timeout") });
    let mut s = crate::demo::sample("wlo1", IfaceRole::Wifi);
    (s.gw, s.isp, s.v6.gw6) = (probe(RefusedBy::Own), probe(RefusedBy::Gateway), probe(RefusedBy::Private));
    let e = Envelope { rec: Record::Sample(s.clone()), ..env(EventKind::Unknown) };
    let Record::Sample(seen) = for_role(&e, &guest()).into_owned().rec else { panic!("a sample") };
    assert_eq!((seen.gw, seen.isp, seen.v6.gw6), (s.gw, s.isp, s.v6.gw6));
}
