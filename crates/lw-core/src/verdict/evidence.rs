//! Facts outside the layer verdict that change the headline (task 0217, ADR 0002).
//!
//! The support pack had sentences of its own for them; now every surface gets them here, so the
//! pack and the web report say the same. Order: other network, then a second DHCP server, then
//! the layer sentence; a layer sentence that says "clean" yields to router resets.

use super::{Headline, with};
use crate::analyze::Report;
use crate::model::Verdict;
use std::collections::BTreeMap;

/// What a report (or the support pack, over its sessions) knows besides the incidents.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Evidence {
    /// The sessions come from different networks. Only a caller that compares sessions knows it
    /// (the support pack); one report never sets it.
    pub other_network: bool,
    /// A second DHCP server answered on the LAN (security event `rogue_gateway`).
    pub rogue_dhcp: bool,
    /// WAN or uptime resets that the router telemetry saw.
    pub router_resets: u32,
}

impl Evidence {
    /// The evidence that one report holds.
    pub fn of_report(r: &Report) -> Self {
        Self {
            other_network: false,
            rogue_dhcp: r.security_events.iter().any(|ev| ev.contains("rogue_gateway")),
            router_resets: r.router.as_ref().filter(|rr| rr.samples > 0).map_or(0, |rr| rr.uptime_resets),
        }
    }
}

/// The headline that the evidence sets before any layer sentence, if any.
pub(super) fn before_layer(verdict: Option<Verdict>, ev: &Evidence) -> Option<Headline> {
    let one = |code, text: &str| Headline { verdict, code, args: BTreeMap::new(), text: text.into() };
    if ev.other_network {
        Some(one("other_network", "Sessions come from different networks — compare metrics separately before filing one ticket."))
    } else if ev.rogue_dhcp {
        Some(one("rogue_dhcp", "A secondary DHCP server/router was detected on the LAN — fix local wiring before blaming the ISP."))
    } else {
        None
    }
}

/// A "clean" layer sentence must not hide router resets that no incident names.
pub(super) fn after_layer(h: Headline, ev: &Evidence) -> Headline {
    if ev.router_resets == 0 || !matches!(h.code, "all_ok_clean" | "single_clean") {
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
