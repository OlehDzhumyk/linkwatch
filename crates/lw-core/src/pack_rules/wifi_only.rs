//! Which Wi-Fi outages of a pack can show a Wi-Fi-only fault (task 0298).

use crate::analyze::{Episode, SessionResult};
use crate::classify::GatewayEvidence;
use crate::compare::{match_networks, one_path::is_one_network};
use crate::model::IfaceRole;
use chrono::{DateTime, Utc};

type Span = (DateTime<Utc>, DateTime<Utc>);

/// The times a cable was measured, each with its session: the span of each session with a wired
/// path that has ticks, without its gaps (no data then, review 0298 r1 f1).
fn cable_spans(sessions: &[SessionResult]) -> Vec<(&SessionResult, Span)> {
    let wired = |s: &&SessionResult| s.report.ifaces.iter().any(|i| i.role == Some(IfaceRole::Ethernet) && i.ticks > 0);
    let spans = |s: &SessionResult| s.report.from.zip(s.report.to).map(|span| without_gaps(span, &s.gaps)).unwrap_or_default();
    sessions.iter().filter(wired).flat_map(|s| spans(s).into_iter().map(move |span| (s, span))).collect()
}

/// `span` with the parts in `gaps` cut out.
fn without_gaps((from, to): Span, gaps: &[Span]) -> Vec<Span> {
    let mut gaps = gaps.to_vec();
    gaps.sort();
    let (mut out, mut cur) = (Vec::new(), from);
    for (gap_from, gap_to) in gaps {
        let end = gap_from.min(to);
        if cur < end {
            out.push((cur, end));
        }
        cur = cur.max(gap_to);
    }
    if cur < to {
        out.push((cur, to));
    }
    out
}

/// Whether the cable of session `cable` can show that `ep` of session `own` was a fault of the
/// radio. An `isp_down` or `wan_down` that analyze did not prove (ADR 0010) needs a cable on the
/// same network, in another session: only that disproves the state (rule 4). The own cable path
/// had no data then, or the episode would not be alone. Every other outage needs no match.
fn can_disprove(cable: &SessionResult, own: &SessionResult, ep: &Episode) -> bool {
    let unproven = GatewayEvidence::is_beyond_router_state(ep.state) && !ep.failed_beyond_radio();
    !unproven || (!std::ptr::eq(cable, own) && is_one_network(match_networks(&cable.network, &own.network).0))
}

/// Whether `ep` is a network-caused outage of a Wi-Fi path of session `own`, that analyze does not
/// place beyond the radio (`Episode::failed_beyond_radio`), at a time a cable that can disprove it
/// was measured ([`can_disprove`]). Only such an outage can show that Wi-Fi failed and the cable
/// did not.
fn is_wifi_only(ep: &Episode, own: &SessionResult, cable: &[(&SessionResult, Span)]) -> bool {
    ep.role == IfaceRole::Wifi
        && ep.is_network_caused()
        && !ep.failed_beyond_radio()
        && cable.iter().any(|&(s, (from, to))| ep.start <= to && from <= ep.end && can_disprove(s, own, ep))
}

/// The Wi-Fi outages of all `sessions` that can show a Wi-Fi-only fault ([`is_wifi_only`]).
#[must_use]
pub fn wifi_only_episodes(sessions: &[SessionResult]) -> u32 {
    let cable = cable_spans(sessions);
    let episodes = sessions.iter().flat_map(|own| own.report.episodes.iter().map(move |ep| (own, ep)));
    let n = episodes.filter(|&(own, ep)| is_wifi_only(ep, own, &cable)).count();
    u32::try_from(n).unwrap_or(u32::MAX)
}
