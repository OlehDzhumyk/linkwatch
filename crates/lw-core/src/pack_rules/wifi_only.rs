//! Which Wi-Fi outages of a pack can show a Wi-Fi-only fault (task 0298).

use super::counted_sessions;
use crate::analyze::{Episode, IfaceReport, SessionResult};
use crate::classify::GatewayEvidence;
use crate::compare::{CompareOpts, match_networks, one_path::is_one_network, path_stayed_up};
use crate::model::{IfaceRole, Verdict};
use chrono::Duration;

/// A measured cable path and its session.
type Cable<'a> = (&'a SessionResult, &'a IfaceReport);

/// The measured cables of the counted sessions ([`counted_sessions`]). The cable of a polluted point
/// disproves nothing (rule M15).
fn cables(sessions: &[SessionResult]) -> Vec<Cable<'_>> {
    let wired = |i: &&IfaceReport| i.role == Some(IfaceRole::Ethernet) && i.measured();
    counted_sessions(sessions).flat_map(|s| s.report.ifaces.iter().filter(wired).map(move |i| (s, i))).collect()
}

/// Whether the cable of session `cable` can show that `ep` of session `own` was a fault of the
/// radio. An `isp_down` or `wan_down` that analyze did not prove (ADR 0010) needs a cable on the
/// same network, in another session: only that disproves the state (rule 4). The own cable path
/// had no data then, or the episode would not be alone. Every other outage needs no match.
fn can_disprove(cable: &SessionResult, own: &SessionResult, ep: &Episode) -> bool {
    let unproven = GatewayEvidence::is_beyond_router_state(ep.state) && !ep.failed_beyond_radio();
    !unproven || (!std::ptr::eq(cable, own) && is_one_network(match_networks(&cable.network, &own.network).0))
}

/// Whether `a` and `b` overlap.
fn overlaps(a: &Episode, b: &Episode) -> bool {
    a.start <= b.end && b.start <= a.end
}

/// Whether a cable of any session that is not polluted failed at the time of `ep` (a
/// network-caused outage): then the Wi-Fi did not fail alone (task 0388). A polluted cable denies
/// nothing (task 0412, rule M15).
fn cable_failed_during(sessions: &[SessionResult], ep: &Episode) -> bool {
    let cable_failed = |c: &Episode| c.role == IfaceRole::Ethernet && overlaps(c, ep) && c.is_network_caused();
    let failed = |s: &SessionResult| s.report.episodes.iter().any(cable_failed);
    counted_sessions(sessions).any(failed)
}

/// Whether the cable stayed up during `ep` of session `own`, by the one rule of the comparison
/// ([`path_stayed_up`], task 0622): an outage of the host or of our own load, a gap and a time without a
/// link do not show the network up. Another session has another clock: it gets the usual tolerance of
/// the comparison.
fn cable_stayed_up((s, path): Cable, own: &SessionResult, ep: &Episode) -> bool {
    let tolerance = if std::ptr::eq(s, own) { Duration::zero() } else { CompareOpts::default().tolerance() };
    path_stayed_up(s, path, (ep.start, ep.end), tolerance)
}

/// Whether `ep` is a network-caused outage of a Wi-Fi path of session `own` while no cable failed
/// ([`cable_failed_during`], task 0388). Then it shows that Wi-Fi failed and the cable did not when
/// analyze or the comparison named it `wifi_problem` (a fine path stayed up), or when analyze does
/// not place it beyond the radio (`Episode::failed_beyond_radio`) and a cable that can disprove it
/// stayed up ([`cable_stayed_up`], [`can_disprove`]); `cables` holds counted sessions only.
fn is_wifi_only(ep: &Episode, own: &SessionResult, sessions: &[SessionResult], cables: &[Cable]) -> bool {
    let disproves = |&cable: &Cable| can_disprove(cable.0, own, ep) && cable_stayed_up(cable, own, ep);
    let beside_cable = || !ep.failed_beyond_radio() && cables.iter().any(disproves);
    ep.role == IfaceRole::Wifi
        && ep.is_network_caused()
        && !cable_failed_during(sessions, ep)
        && (ep.cause == Verdict::WifiProblem || beside_cable())
}

/// The Wi-Fi outages of all `sessions` that can show a Wi-Fi-only fault ([`is_wifi_only`]). A
/// polluted point confirms none, also not with its own cable: the comparison does not either (M15).
#[must_use]
pub fn wifi_only_episodes(sessions: &[SessionResult]) -> u32 {
    let cables = cables(sessions);
    let episodes = counted_sessions(sessions).flat_map(|own| own.report.episodes.iter().map(move |ep| (own, ep)));
    let n = episodes.filter(|&(own, ep)| is_wifi_only(ep, own, sessions, &cables)).count();
    u32::try_from(n).unwrap_or(u32::MAX)
}
