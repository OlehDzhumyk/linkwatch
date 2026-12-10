//! The guest copy of a stored line (`api::guest_view`, task 0486): one row per hard case. The
//! owner gets the line as stored; a guest gets no address of a lease, a trace, a link or the ISP hop.

use crate::Role;
use crate::api::guest_view::{for_role, sample_for};
use crate::model::{
    DhcpLeaseEvent, Envelope, EventKind, HostRole, IfaceRole, LeaseField, LeaseHost, LeaseInfo, LeaseSource, Link6, LinkState,
    NetworkFingerprint, Record,
};

const RESOLVER: [u8; 4] = [9, 9, 9, 9];
const SERVER: [u8; 4] = [8, 8, 4, 4];
const ISP_HOP: [u8; 4] = [8, 8, 8, 8];
const V6: &str = "2001:db8:5::10";
const GW6: &str = "fe80::1";

fn env(kind: EventKind) -> Envelope {
    Envelope {
        v: 1,
        run: "r".into(),
        seq: 1,
        ts: chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        mono_ns: 0,
        rec: Record::Event(kind),
    }
}

fn public(a: [u8; 4]) -> LeaseHost {
    LeaseHost { role: HostRole::Public, addr: Some(a.into()) }
}

fn role(role: HostRole) -> LeaseHost {
    LeaseHost { role, addr: None }
}

fn lease(server: LeaseHost, dns: Vec<LeaseHost>, prev_server: Option<LeaseHost>) -> EventKind {
    let info = LeaseInfo {
        source: LeaseSource::Networkd,
        server: Some(server),
        dns,
        start: None,
        lease_s: Some(60),
        renew_s: None,
        rebind_s: None,
    };
    let changed = prev_server.map(|_| vec![LeaseField::Server]).unwrap_or_default();
    EventKind::DhcpLease(DhcpLeaseEvent { iface: "wlo1".into(), lease: Some(info), changed, prev_server, not_seen: None })
}

fn with_v6() -> LinkState {
    let v6 = Link6 { ipv6: Some(V6.parse().unwrap()), ipv6_dad_failed: true, gateway6: Some(GW6.parse().unwrap()) };
    LinkState { v6, ..Default::default() }
}

fn json(e: &Envelope) -> String {
    serde_json::to_string(e).unwrap()
}

/// Each row: the line, and the texts a guest must not see. The owner gets every line as stored.
#[test]
fn a_guest_gets_no_address_of_a_lease_a_link_or_the_isp_hop() {
    let addr = |a: [u8; 4]| std::net::Ipv4Addr::from(a).to_string();
    let rows: Vec<(&str, EventKind, Vec<String>)> = vec![
        ("a lease with no DNS", lease(public(SERVER), vec![], None), vec![addr(SERVER)]),
        ("a lease whose DNS is the gateway", lease(role(HostRole::Gateway), vec![role(HostRole::Gateway)], None), vec![]),
        (
            "a public resolver of the lease",
            lease(role(HostRole::Gateway), vec![role(HostRole::Gateway), public(RESOLVER)], None),
            vec![addr(RESOLVER)],
        ),
        ("a new server: the server before", lease(role(HostRole::Lan), vec![], Some(public(SERVER))), vec![addr(SERVER)]),
        (
            "IPv6 of a link change",
            EventKind::LinkChange { iface: "wlo1".into(), from: LinkState::default(), to: with_v6() },
            vec![V6.into(), GW6.into()],
        ),
        (
            "the ISP hop of the network",
            EventKind::NetworkInfo { fingerprint: NetworkFingerprint { isp_hop: Some(ISP_HOP.into()), ..Default::default() } },
            vec![addr(ISP_HOP)],
        ),
    ];
    for (case, kind, hidden) in rows {
        let e = env(kind);
        assert_eq!(*for_role(&e, Role::Owner), e, "{case}: the owner gets the line as stored");
        let seen = for_role(&e, Role::View);
        let text = json(&seen);
        for h in &hidden {
            assert!(!text.contains(h.as_str()), "{case}: a guest got {h}: {text}");
        }
        assert!(
            text.contains("wlo1") || matches!(seen.rec, Record::Event(EventKind::NetworkInfo { .. })),
            "{case}: the rest stays: {text}"
        );
        if hidden.is_empty() {
            assert_eq!(*seen, e, "{case}: nothing to hide, the line as stored");
        }
    }
}

/// The roles of a lease stay for a guest; only the addresses go.
#[test]
fn a_guest_keeps_the_roles_of_a_lease() {
    let e = env(lease(public(SERVER), vec![role(HostRole::Gateway), public(RESOLVER)], Some(public(RESOLVER))));
    let seen = for_role(&e, Role::View);
    let want = env(lease(role(HostRole::Public), vec![role(HostRole::Gateway), role(HostRole::Public)], Some(role(HostRole::Public))));
    assert_eq!(*seen, want);
}

/// The last sample of a path: a guest gets no IPv6 address; the flag of a failed DAD stays.
#[test]
fn a_guest_gets_the_last_sample_without_ipv6_addresses() {
    let mut s = crate::demo::sample("wlo1", IfaceRole::Wifi);
    s.link = with_v6();
    assert_eq!(sample_for(&s, Role::Owner), None, "the owner: as stored");
    let seen = sample_for(&s, Role::View).expect("a copy for a guest");
    assert_eq!(seen.link.v6, Link6 { ipv6: None, ipv6_dad_failed: true, gateway6: None });
}
