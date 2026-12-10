//! The one rule of which ticks are measured (task 0470, docs/design/not-measured-time.md §2). The
//! analyzer ingest and the run totals (`analyze::availability::PathTicks`) both call
//! [`tick_class`]; observer time and time without data are found later, from episodes and the
//! report span (`analyze::coverage`).

use super::is_no_link_tick;
use crate::model::{IfaceRole, PathState};

/// What one tick of a path counts as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickClass {
    /// Measured: good or bad, in the denominator of availability.
    Measured,
    /// No link or address ([`is_no_link_tick`]): not measured, never downtime.
    NoLink,
    /// No probe result yet (state `unknown`): not measured, never good (design 0417).
    NoResult,
}

/// The class of one tick: the role of the path, its instantaneous state, and whether the path had
/// link in this run (`classify::has_link`).
pub fn tick_class(role: IfaceRole, state: PathState, linked_in_run: bool) -> TickClass {
    if is_no_link_tick(role, state, linked_in_run) {
        TickClass::NoLink
    } else if state == PathState::Unknown {
        TickClass::NoResult
    } else {
        TickClass::Measured
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use IfaceRole::{Ethernet, Wifi};
    use PathState::{LanDown, LinkDown, NoIp, Ok, Unknown};
    use TickClass::{Measured, NoLink, NoResult};

    #[test]
    fn every_tick_has_one_class() {
        let rows = [
            ("a good wired tick", Ethernet, Ok, true, Measured),
            ("a bad wired tick", Ethernet, LanDown, true, Measured),
            ("a cable out", Ethernet, LinkDown, true, NoLink),
            ("no DHCP on the cable", Ethernet, NoIp, false, NoLink),
            ("a Wi-Fi before its first link", Wifi, LinkDown, false, NoLink),
            ("a Wi-Fi that lost association after link", Wifi, LinkDown, true, Measured),
            ("no probe result yet", Ethernet, Unknown, true, NoResult),
            ("no probe result on a Wi-Fi before link", Wifi, Unknown, false, NoResult),
        ];
        for (name, role, state, linked, want) in rows {
            assert_eq!(tick_class(role, state, linked), want, "{name}");
        }
    }
}
