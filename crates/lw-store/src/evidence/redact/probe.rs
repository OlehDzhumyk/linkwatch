//! The results of the probes in an evidence bundle: a role in place of each address.

use super::Obj;
use crate::model::{HostRole, Ipv4Scope, MultiResult, ProbeRefusal, ProbeResult};
use serde_json::Value;
use std::net::Ipv4Addr;

/// The role of a DNS server address: the gateway of the path, else the lease role of its scope
/// (`HostRole::of_scope`, task 0486 r3): `dns_public`, `lan` or `reserved`.
pub(super) fn dns_role(server: Ipv4Addr, gateway: Option<Ipv4Addr>) -> &'static str {
    if Some(server) == gateway {
        return "dns_router";
    }
    match HostRole::of_scope(Ipv4Scope::of(server)) {
        HostRole::Public => "dns_public",
        HostRole::Lan => "lan",
        _ => "reserved",
    }
}

pub(super) fn probe(p: Option<&ProbeResult>, gateway: Option<Ipv4Addr>) -> Option<Value> {
    // `host_ms`: task 0702 decides it.
    let ProbeResult { ok, rtt_ms, err, server, host_ms: _, refused } = p?;
    let server = server.map(|s| dns_role(s, gateway));
    let refused = refused.as_ref().map(refusal);
    Some(Obj::part().put("ok", ok).put("rtt_ms", rtt_ms).put("err", err).put("server", server).put("refused", refused).done())
}

/// Task 0668: a role and two numbers of the message. The address of the sender is never stored.
fn refusal(r: &ProbeRefusal) -> Value {
    let ProbeRefusal { by, icmp_type, code } = r;
    Obj::part().put("by", by).put("icmp_type", icmp_type).put("code", code).done()
}

pub(super) fn multi(m: &MultiResult) -> Value {
    let MultiResult { ok, of, rtt_ms, host_ms } = m;
    Obj::part().put("ok", ok).put("of", of).put("rtt_ms", rtt_ms).put("host_ms", host_ms).done()
}
