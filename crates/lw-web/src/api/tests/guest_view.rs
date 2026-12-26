//! The guest copy of a stored line (`api::guest_view`, task 0486): one row per hard case. The
//! owner gets the line as stored; a guest gets no address of a lease, a trace, a link or the ISP hop.

use crate::Role;
use crate::api::guest_names::Reader;
use crate::api::guest_view::{for_role, sample_for};
use crate::model::{
    DhcpLeaseEvent, Envelope, EventKind, HostRole, IfaceRole, LeaseField, LeaseHost, LeaseInfo, LeaseSource, Link6, LinkState,
    NetworkFingerprint, Record, RouterSample,
};

mod counters;
mod events;
mod records;
mod sample;
mod text;
mod wifi;

const RESOLVER: [u8; 4] = [9, 9, 9, 9];
const SERVER: [u8; 4] = [8, 8, 4, 4];
const ISP_HOP: [u8; 4] = [8, 8, 8, 8];
const V6: &str = "2001:db8:5::10";
const GW6: &str = "fe80::1";
const GW: [u8; 4] = [10, 77, 0, 1];
const GW_MAC: &str = "02:00:00:00:00:cc";
const BSSID_A: &str = "02:00:00:00:00:aa";
const BSSID_B: &str = "02:00:00:00:00:bb";
const HOST4: [u8; 4] = [192, 0, 2, 10];
/// Invented addresses in a place for a name or a code.
const PLANTED4: &str = "192.0.2.7";
const PLANTED6: &str = "2001:db8::7";
const TRACED: [u8; 4] = [198, 51, 100, 7];

/// A guest of a service that knows no place.
fn guest() -> Reader {
    Reader::Guest(Default::default())
}

fn network_ids() -> NetworkFingerprint {
    NetworkFingerprint {
        gateway_ip: Some(GW.into()),
        gateway_mac: Some(GW_MAC.into()),
        subnet: Some("10.77.0.0/24".into()),
        bssids: vec![BSSID_A.into()],
        isp_hop: None,
    }
}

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

/// A link with an IPv4 address and a gateway (task 0540 f1).
fn with_v4() -> LinkState {
    LinkState { ipv4: Some(HOST4.into()), prefix_len: Some(24), gateway: Some(GW.into()), ..Default::default() }
}

fn trace_to(target: [u8; 4]) -> EventKind {
    EventKind::PathTrace(crate::model::PathTrace {
        iface: "wlo1".into(),
        trigger: crate::model::TraceTrigger::Incident,
        onset: None,
        state: None,
        target: target.into(),
        stop: crate::model::TraceStop::Silent,
        duration_ms: 5,
        hops: Vec::new(),
        error: None,
    })
}

fn public_addr(hash: &str) -> EventKind {
    EventKind::PublicAddr(crate::model::PublicAddrEvent {
        iface: "wlo1".into(),
        source: crate::model::PublicAddrSource::Stun,
        hash: hash.into(),
        class: crate::model::PublicAddrClass::Cgnat,
    })
}

fn json(e: &Envelope) -> String {
    serde_json::to_string(e).unwrap()
}

fn addr(a: [u8; 4]) -> String {
    std::net::Ipv4Addr::from(a).to_string()
}
