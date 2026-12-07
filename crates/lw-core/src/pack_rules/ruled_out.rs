//! What the facts of a pack already rule out (strictly observed facts).

use super::{RuleFacts, limits};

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
    pub wired_ethernet_tested: bool,
    pub ntp_clock_synced: bool,
    pub wifi_power_save_off: bool,
    pub router_zero_reboots: bool,
    pub observer_faults_excluded: bool,
    pub load_incidents_excluded: bool,
    pub host_continuous_uptime: bool,
    /// In the order the pack lists them.
    pub items: Vec<RuledOutItem>,
}

#[must_use]
pub fn ruled_out(f: &RuleFacts) -> RuledOut {
    let audit_has_uptime = f.router_audit_uptime_s.is_some_and(|u| u >= limits::MIN_ROUTER_UPTIME_S);
    let wired_ethernet_tested = f.has_wired;
    let ntp_clock_synced = f.has_sessions && f.all_ntp_synced;
    let wifi_power_save_off = f.has_wifi && !f.any_power_save;
    let router_zero_reboots = f.router_resets == 0 && (f.has_router_telemetry || audit_has_uptime);
    let observer_faults_excluded = f.has_sessions;
    let load_incidents_excluded = f.has_sessions;
    let host_continuous_uptime = f.has_sessions && !f.any_gaps;

    let items = [
        (wired_ethernet_tested, RuledOutItem::WiredTested),
        (ntp_clock_synced, RuledOutItem::NtpSynced),
        (wifi_power_save_off, RuledOutItem::PowerSaveOff),
        (router_zero_reboots, RuledOutItem::RouterNoReboot),
        (host_continuous_uptime, RuledOutItem::HostContinuous),
        (observer_faults_excluded, RuledOutItem::ObserverExcluded(f.observer_incidents)),
        (load_incidents_excluded && f.load_incidents > 0, RuledOutItem::LoadExcluded(f.load_incidents)),
    ]
    .into_iter()
    .filter_map(|(applies, item)| applies.then_some(item))
    .collect();
    RuledOut {
        wired_ethernet_tested,
        ntp_clock_synced,
        wifi_power_save_off,
        router_zero_reboots,
        observer_faults_excluded,
        load_incidents_excluded,
        host_continuous_uptime,
        items,
    }
}
