//! One journal line for each event that a person must see in the journal (task 0542).
//!
//! Only the interface alias, the states and the numbers go to a line. The `detail` of a host alert
//! and every address stay out: they can hold the home's own addresses or names.

use crate::model::{EventKind, PathState, iface_alias};
use tracing::{info, warn};

fn path_is_bad(s: PathState) -> bool {
    !matches!(s, PathState::Ok | PathState::Degraded | PathState::Unknown)
}

/// Logs the line of `ev`, if it has one. Called once for each event, at its emit.
pub(crate) fn event_line(ev: &EventKind) {
    match ev {
        EventKind::StateChange { iface, from, to, prev_duration_s } => {
            let (iface, name_from, name_to) = (iface_alias(iface), from.as_str(), to.as_str());
            if path_is_bad(*to) {
                warn!(iface = %iface, from = name_from, to = name_to, prev_duration_s, "path down");
            } else {
                info!(iface = %iface, from = name_from, to = name_to, prev_duration_s, "path state changed");
            }
        }
        EventKind::VerdictChange { from, to, prev_duration_s, .. } => {
            info!(from = ?from, to = ?to, prev_duration_s, "verdict changed");
        }
        EventKind::ClockJump { wall_delta_s, mono_delta_s } => {
            warn!(wall_delta_s, mono_delta_s, "the clock jumped");
        }
        EventKind::SuspendGap { secs } => info!(secs, "the host was suspended"),
        EventKind::HostAlert { alert, iface, .. } => {
            let iface = iface.as_deref().map(iface_alias).unwrap_or_default();
            warn!(alert = ?alert, iface = &*iface, "host alert (the measuring host, not the network)");
        }
        _ => {}
    }
}
