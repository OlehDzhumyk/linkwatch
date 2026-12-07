//! Which Wi-Fi outages of a pack can show a Wi-Fi-only fault (task 0298).

use crate::analyze::{Episode, SessionResult};
use crate::model::{IfaceRole, PathState};
use chrono::{DateTime, Utc};

/// The times a cable was measured: the span of each session with a wired path that has ticks.
fn cable_spans(sessions: &[SessionResult]) -> Vec<(DateTime<Utc>, DateTime<Utc>)> {
    let wired = |s: &&SessionResult| s.report.ifaces.iter().any(|i| i.role == Some(IfaceRole::Ethernet) && i.ticks > 0);
    sessions.iter().filter(wired).filter_map(|s| s.report.from.zip(s.report.to)).collect()
}

/// The state shows that the gateway answered over the radio: the fault is beyond the radio.
fn beyond_radio(state: PathState) -> bool {
    matches!(state, PathState::IspDown | PathState::WanDown | PathState::DnsDown)
}

/// Whether `ep` is a network-caused outage of a Wi-Fi path at a time a cable was measured
/// (`cable`), that the gateway does not place beyond the radio. Only such an outage can show that
/// Wi-Fi failed and the cable did not.
fn is_wifi_only(ep: &Episode, cable: &[(DateTime<Utc>, DateTime<Utc>)]) -> bool {
    ep.role == IfaceRole::Wifi
        && ep.is_network_caused()
        && !beyond_radio(ep.state)
        && cable.iter().any(|&(from, to)| ep.start <= to && from <= ep.end)
}

/// The Wi-Fi outages of all `sessions` that can show a Wi-Fi-only fault ([`is_wifi_only`]).
#[must_use]
pub fn wifi_only_episodes(sessions: &[SessionResult]) -> u32 {
    let cable = cable_spans(sessions);
    let n = sessions.iter().flat_map(|s| &s.report.episodes).filter(|ep| is_wifi_only(ep, &cable)).count();
    u32::try_from(n).unwrap_or(u32::MAX)
}
