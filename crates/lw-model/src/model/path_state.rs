//! Which path takes part in a comparison of paths ([`PathState::is_comparable`]): the one rule for
//! the live verdict (`classify::verdict_of`), the advisor and every surface that asks "one path or
//! more?" (task 0300).

use super::{IfaceRole, PathState};

impl PathState {
    /// No link or no address (`link_down`, `no_ip`).
    pub fn lacks_link(self) -> bool {
        matches!(self, PathState::LinkDown | PathState::NoIp)
    }

    /// The path takes part in a comparison of paths: its state is known, and it is not a wired
    /// path without link or address (a cable not plugged in is no second path). A Wi-Fi path
    /// without them is a Wi-Fi failure, so it takes part.
    pub fn is_comparable(self, role: IfaceRole) -> bool {
        self != PathState::Unknown && !(role != IfaceRole::Wifi && self.lacks_link())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An unplugged cable takes no part; a Wi-Fi without link is a Wi-Fi failure and takes part.
    #[test]
    fn which_path_takes_part_in_a_comparison() {
        for (role, state, want) in [
            (IfaceRole::Ethernet, PathState::LinkDown, false),
            (IfaceRole::Ethernet, PathState::NoIp, false),
            (IfaceRole::Ethernet, PathState::Unknown, false),
            (IfaceRole::Ethernet, PathState::WanDown, true),
            (IfaceRole::Other, PathState::LinkDown, false),
            (IfaceRole::Wifi, PathState::LinkDown, true),
            (IfaceRole::Wifi, PathState::NoIp, true),
            (IfaceRole::Wifi, PathState::Unknown, false),
            (IfaceRole::Wifi, PathState::Ok, true),
        ] {
            assert_eq!(state.is_comparable(role), want, "{role:?} {state:?}");
        }
    }
}
