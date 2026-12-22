//! A one-path layer beside a concurrent session on the same network (task 0300, ADR 0010).
//!
//! One path names a layer beyond the router from its own evidence (`classify::one_path_verdict`),
//! but it cannot exclude the router or this host. When another session on the same network stayed
//! up during the episode, the router and everything beyond it worked: the episode is no "all
//! paths" outage. It gets the cause that the paths prove together, by the same rule as two paths
//! in one session (`classify::verdict`): a Wi-Fi path that failed beside a fine path is a Wi-Fi
//! fault, a wired one a wired fault.

use super::span::{Span, tolerance};
use super::stayed_up::stayed_up;
use super::{CompareReport, CorrelatedIncident, CorrelatedKind, NetworkMatch};
use crate::analyze::{Episode, SessionResult};
use crate::classify;
use crate::model::{IfaceRole, PathState};

/// A match that puts two sessions on one network: `Same` or `Likely`. `Unknown` proves nothing, so
/// a session with too few fingerprint facts disproves nothing.
pub(crate) fn is_one_network(m: NetworkMatch) -> bool {
    matches!(m, NetworkMatch::Same | NetworkMatch::Likely)
}

/// The pair is on the same network ([`is_one_network`]).
fn same_network(c: &CompareReport, a: &str, b: &str) -> bool {
    c.network_matches.iter().any(|m| ((m.a == a && m.b == b) || (m.a == b && m.b == a)) && is_one_network(m.match_kind))
}

/// The measured paths of the sessions on the same network as `label` that stayed up during `ci` and
/// also during `span`, the time of one episode in it, each in state `Ok`. A point that was up for
/// nearly all of a long incident can be down for all of a short episode in it (task 0613).
fn fine_paths(
    sessions: &[SessionResult],
    c: &CompareReport,
    ci: &CorrelatedIncident,
    label: &str,
    span: Span,
) -> Vec<(IfaceRole, PathState)> {
    let tol = tolerance(c.tolerance_s);
    sessions
        .iter()
        .filter(|s| ci.unaffected.contains(&s.label) && same_network(c, &s.label, label) && stayed_up(s, span, tol))
        .flat_map(|s| s.report.ifaces.iter().filter(|i| i.measured()).filter_map(|i| i.role))
        .map(|r| (r, PathState::Ok))
        .collect()
}

/// The ISP hop never decides the corrected cause: the fine paths are `Ok`, so not every path
/// failed beyond the router (`classify::verdict` names the role of the failing path). Any value
/// gives the same answer.
const ISP_HOP_DOES_NOT_DECIDE: bool = true;

/// The sessions with the episode causes that a concurrent session on the same network corrects;
/// `None` when nothing changes. An incident that no clean observer confirmed corrects nothing, and a
/// polluted observer takes no part in a confirmed incident: it is neither corrected nor a witness
/// (rule M15, task 0412). Only the episodes change: `report.incidents` and the findings keep the
/// analyzer's values, so count the incidents of the result from its episodes.
pub fn reconcile(sessions: &[SessionResult], c: &CompareReport) -> Option<Vec<SessionResult>> {
    let mut out = sessions.to_vec();
    let mut changed = false;
    for ci in c.correlated.iter().filter(|ci| ci.kind != CorrelatedKind::NotConfirmed) {
        for s in out.iter_mut().filter(|s| ci.affected.contains(&s.label)) {
            let during = |e: &Episode| e.start <= ci.end && ci.start <= e.end;
            for ep in s.report.episodes.iter_mut().filter(|e| e.is_one_path_beyond_router() && during(e)) {
                let fine = fine_paths(sessions, c, ci, &s.label, (ep.start, ep.end));
                if fine.is_empty() {
                    continue;
                }
                let cause = classify::verdict(&[fine.as_slice(), &[(ep.role, ep.state)]].concat(), ISP_HOP_DOES_NOT_DECIDE);
                ep.cause = cause;
                changed = true;
            }
        }
    }
    changed.then_some(out)
}
