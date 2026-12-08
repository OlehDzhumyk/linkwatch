//! "The same network" for one path (task 0442, docs/design/target-network.md §3). The only place of
//! this rule: the start rule, the run-time watch and `check` call it.

use crate::model::{IfaceRole, PathTarget, TargetMatch, TargetStep, subnet_cidr};
use std::net::IpAddr;

/// Whether target `b` of one path is the network of target `a`. The first step that has a value on
/// both sides decides:
/// 1. SSID (Wi-Fi paths only): not equal is `Different`; equal goes on, because a new router can
///    keep the SSID (owner Q2).
/// 2. Gateway MAC (6 octets): equal is `Same`, not equal is `Different`.
/// 3. Gateway IP and subnet, both of one address family: both equal is `Same`, one not equal is
///    `Different`. An IPv4 side against an IPv6 side is `Unknown`: an IPv6-only read of an IPv4
///    path says nothing about the network (review r1 f1).
/// 4. Else `Unknown`. A field with no value on one side never decides, so a missing field never
///    splits a session. BSSID is not read: it changes on roaming.
#[must_use]
pub fn same_target(a: &PathTarget, b: &PathTarget) -> TargetMatch {
    if let (Some(x), Some(y)) = (ssid(a), ssid(b))
        && x != y
    {
        return TargetMatch::Different(TargetStep::Ssid);
    }
    if let (Some(x), Some(y)) = (mac(a), mac(b)) {
        return decide(x == y, TargetStep::GatewayMac);
    }
    match (a.gateway_ip, b.gateway_ip, subnet(a), subnet(b)) {
        (Some(ia), Some(ib), Some(sa), Some(sb)) if one_family(&[ia, ib, sa.0, sb.0]) => {
            decide(ia == ib && sa == sb, TargetStep::GatewayIpSubnet)
        }
        _ => TargetMatch::Unknown,
    }
}

/// Fills the fields of `target` that have no value with the known values of `now` (design §3: a
/// fill is not a change). Returns true when a field was filled.
pub fn fill(target: &mut PathTarget, now: &PathTarget) -> bool {
    let before = target.clone();
    if target.gateway_ip.is_none() {
        target.gateway_ip = now.gateway_ip;
    }
    if mac(target).is_none() && mac(now).is_some() {
        target.gateway_mac.clone_from(&now.gateway_mac);
    }
    if subnet(target).is_none() && subnet(now).is_some() {
        target.subnet.clone_from(&now.subnet);
    }
    if ssid(target).is_none() && ssid(now).is_some() {
        target.ssid.clone_from(&now.ssid);
    }
    *target != before
}

/// The first path that is on another network now than in `stored`: its interface and the step that
/// decided. A path that only one side has is not compared, and `stored` empty (a session before task
/// 0442) gives `None`: the session continues as before.
#[must_use]
pub fn first_difference<'a>(stored: &'a [PathTarget], now: &[PathTarget]) -> Option<(&'a str, TargetStep)> {
    stored.iter().find_map(|a| {
        let b = now.iter().find(|b| b.iface == a.iface)?;
        match same_target(a, b) {
            TargetMatch::Different(step) => Some((a.iface.as_str(), step)),
            TargetMatch::Same(_) | TargetMatch::Unknown => None,
        }
    })
}

fn decide(equal: bool, step: TargetStep) -> TargetMatch {
    if equal { TargetMatch::Same(step) } else { TargetMatch::Different(step) }
}

/// A text value; empty is unknown (a hidden SSID reads as an empty one).
fn known(v: Option<&str>) -> Option<&str> {
    v.map(str::trim).filter(|s| !s.is_empty())
}

/// The SSID of a Wi-Fi path; an SSID on another path is not read (review r1 f3).
fn ssid(t: &PathTarget) -> Option<&str> {
    (t.role == IfaceRole::Wifi).then(|| known(t.ssid.as_deref())).flatten()
}

/// The subnet as its network address and prefix; text that does not parse is unknown (review r1 f4).
fn subnet(t: &PathTarget) -> Option<(IpAddr, u8)> {
    let (addr, prefix) = known(t.subnet.as_deref())?.split_once('/')?;
    let (addr, prefix): (IpAddr, u8) = (addr.parse().ok()?, prefix.parse().ok()?);
    let max = if addr.is_ipv4() { 32 } else { 128 };
    if prefix > max {
        return None;
    }
    let normal = subnet_cidr(addr, prefix);
    let (net, _) = normal.split_once('/')?;
    Some((net.parse().ok()?, prefix))
}

fn one_family(ips: &[IpAddr]) -> bool {
    ips.iter().all(IpAddr::is_ipv4) || ips.iter().all(IpAddr::is_ipv6)
}

/// The gateway MAC as 6 octets, `:` or `-` between them. All zeros (an incomplete ARP entry), the
/// broadcast address and any other text are unknown (review r1 f2).
fn mac(t: &PathTarget) -> Option<[u8; 6]> {
    let text = known(t.gateway_mac.as_deref())?;
    let mut octets = [0u8; 6];
    let mut parts = text.split([':', '-']);
    for o in &mut octets {
        let p = parts.next()?;
        // Two hex digits only: `from_str_radix` alone also takes a leading `+` (review r2 f4).
        if p.len() != 2 || !p.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *o = u8::from_str_radix(p, 16).ok()?;
    }
    let placeholder = octets == [0; 6] || octets == [0xff; 6];
    (parts.next().is_none() && !placeholder).then_some(octets)
}

#[cfg(test)]
mod tests;
