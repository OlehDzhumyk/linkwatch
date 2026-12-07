//! Which Wi-Fi outages of a pack can show a Wi-Fi-only fault (task 0298).

use crate::analyze::{Episode, SessionResult};
use crate::model::{IfaceRole, PathState};
use chrono::{DateTime, Utc};

type Span = (DateTime<Utc>, DateTime<Utc>);

/// The times a cable was measured: the span of each session with a wired path that has ticks,
/// without its gaps (no data then, review 0298 r1 f1).
fn cable_spans(sessions: &[SessionResult]) -> Vec<Span> {
    let wired = |s: &&SessionResult| s.report.ifaces.iter().any(|i| i.role == Some(IfaceRole::Ethernet) && i.ticks > 0);
    let measured = |s: &SessionResult| s.report.from.zip(s.report.to).map(|span| without_gaps(span, &s.gaps)).unwrap_or_default();
    sessions.iter().filter(wired).flat_map(measured).collect()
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

/// The state shows that the gateway answered over the radio: the fault is beyond the radio.
fn beyond_radio(state: PathState) -> bool {
    matches!(state, PathState::IspDown | PathState::WanDown | PathState::DnsDown)
}

/// Whether `ep` is a network-caused outage of a Wi-Fi path at a time a cable was measured
/// (`cable`), that the gateway does not place beyond the radio. Only such an outage can show that
/// Wi-Fi failed and the cable did not.
fn is_wifi_only(ep: &Episode, cable: &[Span]) -> bool {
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
