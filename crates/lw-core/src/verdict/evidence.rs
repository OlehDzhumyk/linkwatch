//! Facts outside the layer verdict that change the headline (task 0217, ADR 0002).
//!
//! The support pack had sentences of its own for them; now every surface gets them here, so the
//! pack and the web report say the same. Order: other network, then a changed DHCP server, then
//! the layer sentence; a layer sentence that says "clean" yields to router resets. A cable path
//! that stayed up while a Wi-Fi path failed makes a single-path layer a Wi-Fi layer.
//!
//! In the live view a failing layer that the monitor sees now keeps its sentence when the last
//! DHCP server change came long before the outage began (`dhcp_age`, task 0291). The change
//! stays in the findings (`f_security`) and in the security events. A recent change, or one of
//! unknown age, keeps the DHCP headline. A report without a live verdict keeps the DHCP headline
//! (owner decision: it overrides a line outage only when the DHCP server changed).

use super::{Counts, Headline, dhcp_age, with};
use crate::analyze::Report;
use crate::model::Verdict;
use std::collections::BTreeMap;

/// What a report (or the support pack, over its sessions) knows besides the incidents.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Evidence {
    /// The sessions come from different networks. Only a caller that compares sessions knows it
    /// (the support pack); one report never sets it.
    pub other_network: bool,
    /// The DHCP server of the LAN changed (`Report::last_dhcp_server_change`).
    pub dhcp_server_changed: bool,
    /// WAN or uptime resets that the router telemetry saw.
    pub router_resets: u32,
    /// A cable path stayed up while a Wi-Fi path failed. Only a caller that compares sessions
    /// knows it (the support pack: a Wi-Fi-only session beside a concurrent cable session).
    pub wifi_only: bool,
}

impl Evidence {
    /// The evidence that one report holds.
    pub fn of_report(r: &Report) -> Self {
        Self {
            other_network: false,
            dhcp_server_changed: r.last_dhcp_server_change.is_some(),
            router_resets: r.router.as_ref().filter(|rr| rr.samples > 0).map_or(0, |rr| rr.uptime_resets),
            wifi_only: false,
        }
    }
}

/// The layer verdict with the evidence: a single path that failed while a cable path stayed up
/// failed on Wi-Fi.
pub(super) fn layer(layer: Option<Verdict>, ev: &Evidence) -> Option<Verdict> {
    if ev.wifi_only && layer == Some(Verdict::SinglePath) { Some(Verdict::WifiProblem) } else { layer }
}

/// The running monitor sees a failing layer now (`c.one_path.live`: the verdict is the live one), and
/// the last DHCP server change came long before the open outage of the report began. `SinglePath`
/// names no layer, and `AllOk` and `Unknown` are no outage.
fn old_change_before_live_outage(verdict: Option<Verdict>, c: &Counts) -> bool {
    let outage = verdict.is_some_and(|v| !matches!(v, Verdict::AllOk | Verdict::SinglePath | Verdict::Unknown));
    c.one_path.live.is_some() && outage && dhcp_age::is_old(c.dhcp_change_lead_s)
}

/// The key in `Headline::args` of an evidence sentence of a pack in which every point is polluted
/// (task 0436). `text::localized` reads it and adds the same words in Ukrainian.
pub(super) const EVERY_POINT_BUSY: &str = "every_point_busy";

/// The headline that the evidence of `c` sets before any layer sentence, if any. These sentences
/// come before `all_points_polluted`, so they say it themselves (task 0436, owner 2026-12-08).
pub(super) fn before_layer(verdict: Option<Verdict>, c: &Counts) -> Option<Headline> {
    let ev = &c.evidence;
    let one = |code, text: &str| {
        let busy = c.all_points_polluted;
        let args = busy.then(|| (EVERY_POINT_BUSY.to_string(), "1".to_string())).into_iter().collect::<BTreeMap<_, _>>();
        let end = if busy { ", and every point was busy." } else { "." };
        Headline { verdict, code, args, text: format!("{text}{end}") }
    };
    if ev.other_network {
        Some(one("other_network", "Sessions come from different networks — compare metrics separately before filing one ticket"))
    } else if ev.dhcp_server_changed && !old_change_before_live_outage(verdict, c) {
        Some(one(
            "dhcp_server_changed",
            "The DHCP server of the LAN changed during the session — check for another router or DHCP server before blaming the ISP",
        ))
    } else {
        None
    }
}

/// The sentences that call the network healthy, with or without excluded incidents (observer
/// host, our own speed test) or a silent router. A network incident never gets here: its layer sentence stands.
const HEALTHY_CODES: [&str; 6] = ["gateway_silent", "all_ok_clean", "single_clean", "all_ok_observer", "all_ok_load", "single_load"];

/// A "healthy" sentence must not hide router resets that no incident names (task 0263 item 1).
pub(super) fn after_layer(h: Headline, ev: &Evidence) -> Headline {
    if ev.router_resets == 0 || !HEALTHY_CODES.contains(&h.code) {
        return h;
    }
    with(
        h.verdict,
        "router_resets",
        "n",
        ev.router_resets.to_string(),
        "Router telemetry shows WAN or uptime resets during the session; no single outage names the router.".into(),
    )
}
