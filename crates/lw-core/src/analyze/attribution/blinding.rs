//! Incident attribution, section 10 (masking, phase 1): which elements an incident cannot judge.

use super::{Attribution, Blind, BlindCause, Confidence, Element, Finding, IncidentFacts, limits};
use crate::model::IfaceRole;

/// Section 10 (masking, phase 1): which elements this incident cannot judge. An independent
/// path or a trusted router log unblinds; a condition below its threshold never blinds. A weak or
/// busy radio blinds nothing in an episode that proves it failed beyond the router: the router
/// answered in its bad ticks, so the radio carried them (ADR 0010).
pub(super) fn apply_masking(f: &IncidentFacts, r: &mut Finding) {
    if r.attribution.is_observer() {
        return;
    }
    let wifi = f.role == IfaceRole::Wifi;
    let trusted_router_hit = f.router_hit && !f.clock_unsynced;
    let independent = f.comparable_paths > 0
        || !f.other_failed.is_empty()
        || trusted_router_hit
        || f.router_reboot_near
        || f.router_wan_down_near
        || (wifi && (f.ap_disconnect || f.channel_switch_near));
    if f.router_hit && f.clock_unsynced {
        r.blinded.push(Blind {
            element: Element::Line,
            by: BlindCause::ClockUnsynced,
            msg: crate::msg!(
                "b_clock_unsynced",
                "The host clock was not synchronized: a router log line near this time was not used as evidence."
            ),
        });
    }
    let cause = if !wifi || independent || f.beyond_router_proven {
        None
    } else if let Some(b) = f.busy_pct.filter(|b| *b >= limits::BUSY_CHANNEL_PCT) {
        Some((
            BlindCause::BusyChannel,
            crate::msg!(
                "b_busy_channel",
                "The Wi-Fi channel was {pct}% busy: this drop cannot show whether the router or the line failed.",
                pct = format!("{b:.0}")
            ),
        ))
    } else {
        f.signal_dbm.filter(|s| crate::limits::is_weak_signal(*s)).map(|s| {
            (
                BlindCause::WeakSignal,
                crate::msg!(
                    "b_weak_signal",
                    "The Wi-Fi signal was weak ({dbm} dBm): this drop cannot show whether the router or the line failed.",
                    dbm = format!("{s:.0}")
                ),
            )
        })
    };
    if let Some((by, msg)) = cause {
        for element in [Element::Router, Element::Line] {
            r.blinded.push(Blind { element, by, msg: msg.clone() });
        }
        // A host share never makes the network blame stronger: host plus network is blinded too.
        if matches!(r.attribution, Attribution::Network | Attribution::NetworkDespiteHost | Attribution::HostAndNetwork) {
            r.attribution = Attribution::Inconclusive;
            r.confidence = Confidence::Low;
            r.flip = Some(crate::msg!(
                "a_flip_inconclusive",
                "A second path (for example Ethernet) or the router log would show whether the router or the line failed."
            ));
        }
    }
}
