//! Incident attribution, section 10 (masking, phase 1): which elements an incident cannot judge.

use super::{Attribution, Blind, BlindCause, Confidence, Element, Finding, IncidentFacts, busy};
use crate::model::IfaceRole;

/// Section 10 (masking, phase 1): which elements this incident cannot judge. An independent
/// path or a trusted router log unblinds; a condition below its threshold never blinds. A weak or
/// busy radio blinds nothing in an episode that proves it failed beyond the router: the router
/// answered in its bad ticks, so the radio carried them (ADR 0010). On a busy channel two more things
/// are not independent (ADR 0025): another Wi-Fi path that failed on busy air as well, and an end of the
/// link that is only a timeout.
pub(super) fn apply_masking(f: &IncidentFacts, r: &mut Finding) {
    if r.attribution.is_observer() {
        return;
    }
    let wifi = f.role == IfaceRole::Wifi;
    let trusted_router_hit = f.router_hit && !f.clock_unsynced;
    let other_path = (f.comparable_paths > 0 || !f.other_failed.is_empty()) && !f.others_on_busy_air;
    let busy_air = busy::of(f);
    let ap_ended_link = f.ap_disconnect && !(f.ap_timeout_only && busy_air.is_some());
    let independent = other_path
        || trusted_router_hit
        || f.router_reboot_near
        || f.router_wan_down_near
        || (wifi && (ap_ended_link || f.channel_switch_near));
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
    } else if let Some(b) = busy_air {
        Some((BlindCause::BusyChannel, b.blind))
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
