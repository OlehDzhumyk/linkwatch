//! Our speed test loads the WAN that every path behind the same gateway shares (rule A15 of
//! docs/INCIDENT-ATTRIBUTION.md, task 0541). A sample carries `speedtest_active` only on the
//! interface that the test runs on (task 0354), so this stage adds the test to the episodes of
//! the other paths behind the same gateway. The attribution then treats it as for the tested path:
//! with another path failing too it is a load incident, alone it is own load (A14).
//!
//! The rule lives here once: the samples keep the per-interface flag; the analyzer decides from
//! the `speed` stream and the WAN keys of each path ([`WanKeys`]) which paths share the WAN.

use super::episodes::ClosedEp;
use crate::analyze::limits::tick_floor;
use crate::model::{EventKind, PublicAddrClass, SessionMeta, SpeedResult, mac_octets};
use chrono::{DateTime, Duration, Utc};
use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

/// What tells the WAN of one path (task 0544, review 0541 f1 and 0544 f1), strongest key first:
/// the public address hashes of class `public` (they name the WAN; a CGNAT or private address is
/// shared by other customers or hides a NAT), the gateway MAC hashes (with the run: the hash key
/// is new in each run; a repeater can rewrite the MAC, so it names only a LAN device), and the
/// default gateway addresses. Two homes' routers often have the same private address.
#[derive(Debug, Default)]
pub(in crate::analyze) struct WanKeys {
    public: BTreeSet<String>,
    gw_macs: BTreeSet<(String, String)>,
    gateways: BTreeSet<Ipv4Addr>,
}

/// The WAN keys of every path, by interface name.
pub(in crate::analyze) type WanKeysByPath = BTreeMap<String, WanKeys>;

/// Adds the default gateway `g` of a sample of `iface`.
pub(in crate::analyze) fn add_gateway(keys: &mut WanKeysByPath, iface: &str, g: Ipv4Addr) {
    // `entry` would allocate the key on every sample; a new path is rare.
    match keys.get_mut(iface) {
        Some(k) => {
            k.gateways.insert(g);
        }
        None => {
            keys.entry(iface.to_string()).or_default().gateways.insert(g);
        }
    }
}

/// Whether `meta.json` has a router MAC that names no router (task 0648). The host then hid the MAC, and
/// a hash of the session can be the one of the placeholder, equal on each path. The key of the hash is
/// not stored, so no one can tell which: no hash of this session counts.
///
/// The answer depends on what `meta.json` holds at the time of the analysis, not on what the host saw
/// during the session. The first real MAC replaces a stored placeholder (`fill_mac`). What follows: the
/// answer is then `false`, a hash of the placeholder from before counts again, and it can join two
/// paths with different routers as one WAN. So two analyses of one session can differ. Only a session
/// that a version before task 0648 recorded can have such a hash: `rtnl_events` hashes no placeholder now.
pub(in crate::analyze) fn mac_hidden(meta: &SessionMeta) -> bool {
    let of_paths = meta.targets.iter().map(|t| &t.gateway_mac);
    let mut stored = of_paths.chain(meta.network.iter().map(|n| &n.gateway_mac)).flatten();
    stored.any(|m| mac_octets(m).is_none())
}

/// Adds the key that the event `ev` of the run `run` carries: a gateway MAC hash of a link
/// event, or the public address of class `public`. Other events carry none. `mac_hidden`: the hashes
/// of this session say nothing ([`mac_hidden`]).
pub(in crate::analyze) fn add_event_key(keys: &mut WanKeysByPath, run: &str, ev: &EventKind, mac_hidden: bool) {
    match ev {
        EventKind::Rtnl(_) if mac_hidden => {}
        EventKind::Rtnl(r) => {
            if let (Some(iface), Some(h)) = (&r.iface, &r.gateway_mac_hash) {
                keys.entry(iface.clone()).or_default().gw_macs.insert((run.to_string(), h.clone()));
            }
        }
        EventKind::PublicAddr(p) if p.class == PublicAddrClass::Public && !p.hash.is_empty() => {
            keys.entry(p.iface.clone()).or_default().public.insert(p.hash.clone());
        }
        _ => {}
    }
}

/// The time one speed test loaded the WAN: from the `speed` record, which the store writes when
/// the test ends. `secs` is the time of the body, so the window starts one tick earlier for the
/// connection set-up ([`SpeedLoad::of`]).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::analyze) struct SpeedLoad {
    pub iface: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

impl SpeedLoad {
    /// The load window of the test `r` that ended at `end`. A test that moved no bytes loaded
    /// nothing: `None`.
    pub(in crate::analyze) fn of(end: DateTime<Utc>, r: &SpeedResult, tick_s: f64) -> Option<Self> {
        if r.bytes == 0 || !r.secs.is_finite() || r.secs <= 0.0 {
            return None;
        }
        let lead_ms = ((r.secs + tick_floor(tick_s)) * 1000.0).round() as i64;
        Some(Self { iface: r.iface.clone(), start: end - Duration::milliseconds(lead_ms), end })
    }
}

/// Whether two paths share the WAN. The strongest key that both paths have decides: the same
/// public address, else the same gateway device in one run, else the same default gateway address
/// at some time of the session. A path without any key shares nothing: its drop stays network
/// evidence. Limit: the MAC hash comes only with a neighbour change and the public address only
/// with STUN (off by default), so most sessions fall back to the gateway address.
fn share_wan(a: Option<&WanKeys>, b: Option<&WanKeys>) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    if !a.public.is_empty() && !b.public.is_empty() {
        return !a.public.is_disjoint(&b.public);
    }
    let runs = |k: &WanKeys| k.gw_macs.iter().map(|(r, _)| r.clone()).collect::<BTreeSet<_>>();
    if !runs(a).is_disjoint(&runs(b)) {
        return !a.gw_macs.is_disjoint(&b.gw_macs);
    }
    !a.gateways.is_disjoint(&b.gateways)
}

/// Adds the ticks of a speed test on another path behind the same gateway to the own speed-test
/// ticks of each episode (`flags.own.speedtest`). A count from the samples (the tested path, or an
/// old session that flagged every path) stays when it is larger. Also adds the note of the test.
pub(in crate::analyze) fn add_shared_load(episodes: &mut [ClosedEp], loads: &[SpeedLoad], keys: &WanKeysByPath, tick_s: f64) {
    let tick_ms = (tick_floor(tick_s) * 1000.0) as i64;
    for ep in episodes.iter_mut() {
        let mine = keys.get(&ep.iface);
        let overlap_ms: i64 = loads
            .iter()
            .filter(|l| l.iface != ep.iface && share_wan(mine, keys.get(&l.iface)))
            .map(|l| (ep.end.min(l.end) - ep.start.max(l.start)).num_milliseconds().max(0))
            .sum();
        if overlap_ms == 0 {
            continue;
        }
        // Each bad tick of the episode in the window counts, at least one.
        let ticks = u32::try_from((overlap_ms + tick_ms - 1) / tick_ms).unwrap_or(u32::MAX).clamp(1, ep.ticks.max(1));
        if ticks > ep.flags.own.speedtest {
            ep.flags.own.speedtest = ticks;
        }
        if !ep.context.iter().any(|m| m.code == "c_own_speed") {
            ep.context.push(crate::msg!("c_own_speed", "monitor's own speed test was running"));
        }
    }
}
