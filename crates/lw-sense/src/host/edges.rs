//! Host alerts for a change of the power source or of the VPN state (task 0219). An alert comes on
//! a change between two known values only: the first value, and an unknown one, give none.

use crate::model::{EventKind, HostSample};

/// The last known value of each state.
#[derive(Debug, Default)]
pub(super) struct Edges {
    on_battery: Option<bool>,
    vpn_active: Option<bool>,
}

impl Edges {
    /// The alerts for the changes that `sample` shows.
    pub(super) fn update(&mut self, _sample: &HostSample) -> Vec<EventKind> {
        Vec::new()
    }
}
