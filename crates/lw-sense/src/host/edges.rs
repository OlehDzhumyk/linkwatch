//! Host alerts for a change of the power source or of the VPN state (task 0219). An alert comes on
//! a change between two known values only: the first value gives none, and an unknown value
//! (a read error) gives none and keeps the last known one.

use crate::model::{EventKind, HostAlertKind, HostSample};

/// The last known value of each state.
#[derive(Debug, Default)]
pub(super) struct Edges {
    on_battery: Option<bool>,
    tunnel_up: Option<bool>,
}

/// Remembers `now`; true when it differs from the last known value.
fn changed(last: &mut Option<bool>, now: Option<bool>) -> Option<bool> {
    let now = now?;
    let moved = last.is_some_and(|l| l != now);
    *last = Some(now);
    moved.then_some(now)
}

impl Edges {
    /// Forgets the last tunnel state: the next value is a first value and gives no alert.
    pub(super) fn forget_tunnel(&mut self) {
        self.tunnel_up = None;
    }

    /// The alerts for the changes that `sample` shows.
    pub(super) fn update(&mut self, sample: &HostSample) -> Vec<EventKind> {
        let mut out = Vec::new();
        if let Some(now) = changed(&mut self.on_battery, sample.on_battery) {
            let (alert, detail) = if now {
                (HostAlertKind::AcPowerLost, "the host runs on its battery (spoils: Wi-Fi power save, CPU limits)")
            } else {
                (HostAlertKind::AcPowerBack, "the host is on mains power again")
            };
            out.push(EventKind::host_alert(alert, detail, None));
        }
        if let Some(now) = changed(&mut self.tunnel_up, sample.tunnel_up) {
            let route = if sample.vpn_default_route == Some(true) { "the default route uses it" } else { "not the default route" };
            let (alert, detail) = if now {
                (HostAlertKind::VpnUp, format!("a VPN or tunnel interface is up ({route})"))
            } else {
                (HostAlertKind::VpnDown, "the VPN or tunnel interface is gone".to_string())
            };
            out.push(EventKind::host_alert(alert, detail, None));
        }
        out
    }
}
