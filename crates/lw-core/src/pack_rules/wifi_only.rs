//! Which Wi-Fi outages of a pack can show a Wi-Fi-only fault (task 0298).

use crate::analyze::{Episode, SessionResult};
use crate::classify::GatewayEvidence;
use crate::compare::{is_polluted, match_networks, one_path::is_one_network};
use crate::model::{IfaceRole, Verdict};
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

/// Whether `a` and `b` overlap.
fn overlaps(a: &Episode, b: &Episode) -> bool {
    a.start <= b.end && b.start <= a.end
}

/// The cable episodes of `s` at the time of `ep`.
fn cable_episodes_during<'a>(s: &'a SessionResult, ep: &'a Episode) -> impl Iterator<Item = &'a Episode> {
    s.report.episodes.iter().filter(move |c| c.role == IfaceRole::Ethernet && overlaps(c, ep))
}

/// Whether a cable of any session that is not polluted failed at the time of `ep` (a
/// network-caused outage): then the Wi-Fi did not fail alone (task 0388). A polluted cable denies
/// nothing (task 0412, rule M15).
fn cable_failed_during(sessions: &[SessionResult], ep: &Episode) -> bool {
    let failed = |s: &SessionResult| cable_episodes_during(s, ep).any(Episode::is_network_caused);
    sessions.iter().any(|s| !is_polluted(s, sessions.len()) && failed(s))
}

/// Whether session `s` measured its cable for all of `ep` and the cable had no outage then (of
/// any origin: an outage of the host or of our own load does not show the network up).
fn cable_stayed_up(s: &SessionResult, (from, to): Span, ep: &Episode) -> bool {
    from <= ep.start && ep.end <= to && cable_episodes_during(s, ep).next().is_none()
}

/// Whether `ep` is a network-caused outage of a Wi-Fi path of session `own` while no cable failed
/// ([`cable_failed_during`], task 0388). Then it shows that Wi-Fi failed and the cable did not when
/// analyze or the comparison named it `wifi_problem` (a fine path stayed up), or when analyze does
/// not place it beyond the radio (`Episode::failed_beyond_radio`) and a cable that can disprove it
/// stayed up ([`cable_stayed_up`], [`can_disprove`]) and its observer is not polluted (rule M15).
fn is_wifi_only(ep: &Episode, own: &SessionResult, sessions: &[SessionResult], cable: &[(&SessionResult, Span)]) -> bool {
    let disproves = |s, span| !is_polluted(s, sessions.len()) && cable_stayed_up(s, span, ep) && can_disprove(s, own, ep);
    let beside_cable = || !ep.failed_beyond_radio() && cable.iter().any(|&(s, span)| disproves(s, span));
    ep.role == IfaceRole::Wifi
        && ep.is_network_caused()
        && !cable_failed_during(sessions, ep)
        && (ep.cause == Verdict::WifiProblem || beside_cable())
}

/// The Wi-Fi outages of all `sessions` that can show a Wi-Fi-only fault ([`is_wifi_only`]). A
/// polluted point confirms none, also not with its own cable: the comparison does not either (M15).
#[must_use]
pub fn wifi_only_episodes(sessions: &[SessionResult]) -> u32 {
    let cable = cable_spans(sessions);
    let confirming = sessions.iter().filter(|s| !is_polluted(s, sessions.len()));
    let episodes = confirming.flat_map(|own| own.report.episodes.iter().map(move |ep| (own, ep)));
    let n = episodes.filter(|&(own, ep)| is_wifi_only(ep, own, sessions, &cable)).count();
    u32::try_from(n).unwrap_or(u32::MAX)
}
