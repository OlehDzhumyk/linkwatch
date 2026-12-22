//! What the facts of a pack already rule out (strictly observed facts).

use super::{ClockSync, RuleFacts, limits};

/// One line of the "already ruled out" list. The pack writes the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuledOutItem {
    WiredTested,
    NtpSynced,
    PowerSaveOff,
    RouterNoReboot,
    HostContinuous,
    /// The number of incidents of the measuring host, left out of the network ones.
    ObserverExcluded(u32),
    /// The number of incidents under load, left out of the network ones.
    LoadExcluded(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuledOut {
    /// In the order the pack lists them. [`RuledOutItem::ObserverExcluded`] is there for every
    /// pack with a session, also with a count of 0.
    pub items: Vec<RuledOutItem>,
}

#[must_use]
pub fn ruled_out(f: &RuleFacts) -> RuledOut {
    let audit_has_uptime = f.router_audit_uptime_s.is_some_and(|u| u >= limits::MIN_ROUTER_UPTIME_S);
    let items = [
        (f.has_wired, RuledOutItem::WiredTested),
        (f.has_sessions && f.clock == ClockSync::Synced, RuledOutItem::NtpSynced),
        (f.has_wifi && !f.power_save_unread && !f.any_power_save, RuledOutItem::PowerSaveOff),
        (f.router_resets == 0 && (f.has_router_telemetry || audit_has_uptime), RuledOutItem::RouterNoReboot),
        (f.has_sessions && !f.any_gaps, RuledOutItem::HostContinuous),
        (f.has_sessions, RuledOutItem::ObserverExcluded(f.observer_incidents)),
        (f.has_sessions && f.load_incidents > 0, RuledOutItem::LoadExcluded(f.load_incidents)),
    ]
    .into_iter()
    .filter_map(|(applies, item)| applies.then_some(item))
    .collect();
    RuledOut { items }
}
