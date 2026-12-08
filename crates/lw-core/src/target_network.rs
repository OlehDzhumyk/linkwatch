//! "The same network" for one path (task 0442, docs/design/target-network.md §3). The only place of
//! this rule: the start rule, the run-time watch and `check` call it.

use crate::model::{PathTarget, TargetMatch, TargetStep};

/// Whether target `b` of one path is the network of target `a`. The first step that has a value on
/// both sides decides:
/// 1. SSID (Wi-Fi only): not equal is `Different`; equal goes on, because a new router can keep the
///    SSID (owner Q2).
/// 2. Gateway MAC: equal is `Same`, not equal is `Different`.
/// 3. Gateway IP and subnet: both equal is `Same`, one not equal is `Different`.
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
        return decide(x.eq_ignore_ascii_case(y), TargetStep::GatewayMac);
    }
    match (a.gateway_ip, b.gateway_ip, subnet(a), subnet(b)) {
        (Some(ia), Some(ib), Some(sa), Some(sb)) => decide(ia == ib && sa == sb, TargetStep::GatewayIpSubnet),
        _ => TargetMatch::Unknown,
    }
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

fn ssid(t: &PathTarget) -> Option<&str> {
    known(t.ssid.as_deref())
}

fn subnet(t: &PathTarget) -> Option<&str> {
    known(t.subnet.as_deref())
}

/// The gateway MAC; all zeros (an incomplete ARP entry) is unknown.
fn mac(t: &PathTarget) -> Option<&str> {
    known(t.gateway_mac.as_deref()).filter(|m| m.chars().any(|c| c.is_ascii_hexdigit() && c != '0'))
}

#[cfg(test)]
mod tests;
