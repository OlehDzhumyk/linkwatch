//! What a reader that is not the owner may see of a stored line (task 0483 f1, ADR 0017): a
//! `path_trace` event loses its hop addresses, and a `mark` event its note (task 0428, design
//! canary-mark-and-stats §1.2 rule 2). A sample or a `link_change` event loses the host's global
//! IPv6 address and the IPv6 gateway (task 0462: the address holds the home's delegated prefix).
//! A `dhcp_lease` event loses the addresses of its servers and a `network_info` event the ISP hop
//! (task 0486: they name the ISP as the trace hops do); the roles stay.
//! The owner keeps them (the ISP hop is shown to the owner already). Used by `/api/events`,
//! `/api/sessions/{id}/events`, the `/api/live` feed and `/api/status`.
//!
//! Every record type and event kind is named below, with no `_` arm (task 0486): a new kind does
//! not compile until it is decided here.

use crate::Role;
use crate::model::{DhcpLeaseEvent, Envelope, EventKind, LeaseHost, Link6, LinkState, Record, Sample};
use std::borrow::Cow;

/// `env` as `role` may see it. No copy when nothing is taken away.
pub(crate) fn for_role(env: &Envelope, role: Role) -> Cow<'_, Envelope> {
    if role == Role::Owner {
        return Cow::Borrowed(env);
    }
    let mut out = env.clone();
    strip(&mut out.rec);
    if out == *env { Cow::Borrowed(env) } else { Cow::Owned(out) }
}

/// The last sample of a path as a reader that is not the owner may see it; `None`: as stored.
pub(crate) fn sample_for(s: &Sample, role: Role) -> Option<Sample> {
    if role == Role::Owner {
        return None;
    }
    let mut out = s.clone();
    drop_v6_address(&mut out.link);
    (out != *s).then_some(out)
}

/// Takes from `rec` every value that only the owner may see.
fn strip(rec: &mut Record) {
    match rec {
        Record::Sample(s) => drop_v6_address(&mut s.link),
        Record::Event(ev) => strip_event(ev),
        // As stored (unchanged by task 0486): no feed of a guest holds them today.
        Record::Wifi(_)
        | Record::Survey { .. }
        | Record::ChannelLoad(_)
        | Record::Scan(_)
        | Record::Speed(_)
        | Record::Heartbeat { .. }
        | Record::Host(_)
        | Record::Router(_)
        | Record::Lan(_)
        | Record::Counters(_)
        | Record::Unknown => {}
    }
}

fn strip_event(ev: &mut EventKind) {
    match ev {
        EventKind::PathTrace(t) => t.hops.iter_mut().for_each(|h| h.addr = None),
        EventKind::Mark(m) => m.note = None,
        EventKind::LinkChange { from, to, .. } => [from, to].into_iter().for_each(drop_v6_address),
        EventKind::DhcpLease(d) => drop_lease_addresses(d),
        EventKind::NetworkInfo { fingerprint } => fingerprint.isp_hop = None,
        // As stored: a guest saw these before task 0486, and none holds a lease, trace or IPv6
        // address. `Unknown` holds no field.
        EventKind::Start { .. }
        | EventKind::Stop { .. }
        | EventKind::StateChange { .. }
        | EventKind::VerdictChange { .. }
        | EventKind::Roam { .. }
        | EventKind::ChannelChange { .. }
        | EventKind::ClockJump { .. }
        | EventKind::SuspendGap { .. }
        | EventKind::DroppedRecords { .. }
        | EventKind::TaskRestart { .. }
        | EventKind::DiskPressure { .. }
        | EventKind::Note { .. }
        | EventKind::Reconnect { .. }
        | EventKind::WifiDisconnect { .. }
        | EventKind::HostAlert { .. }
        | EventKind::Security { .. }
        | EventKind::Rtnl(_)
        | EventKind::Uevent(_)
        | EventKind::NetworkChange(_)
        | EventKind::Retention(_)
        | EventKind::LogFact(_)
        | EventKind::Readiness { .. }
        | EventKind::EvidenceLevel(_)
        | EventKind::Pmtu(_)
        | EventKind::Unknown => {}
    }
}

/// Every IPv6 address of the link goes: the IPv6 part is cleared as a whole, so a later address
/// field goes too (fails closed). The flag of a failed DAD stays: it is an observer fact.
fn drop_v6_address(l: &mut LinkState) {
    l.v6 = Link6 { ipv6_dad_failed: l.v6.ipv6_dad_failed, ..Link6::default() };
}

/// The addresses of the DHCP server, the DNS servers and the server before; their roles stay.
fn drop_lease_addresses(d: &mut DhcpLeaseEvent) {
    let lease = d.lease.iter_mut().flat_map(|l| l.server.iter_mut().chain(l.dns.iter_mut()));
    lease.chain(d.prev_server.iter_mut()).for_each(|h: &mut LeaseHost| h.addr = None);
}
