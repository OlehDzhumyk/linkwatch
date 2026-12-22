//! A one-path layer beside a concurrent session on the same network (task 0300, ADR 0010).
//!
//! One path names a layer beyond the router from its own evidence (`classify::one_path_verdict`),
//! but it cannot exclude the router or this host. When a path of another session on the same network
//! stayed up during the episode, the router and everything beyond it worked: the episode is no "all
//! paths" outage. It gets the cause that the paths prove together, by the same rule as two paths
//! in one session (`classify::verdict`): a Wi-Fi path that failed beside a fine path is a Wi-Fi
//! fault, a wired one a wired fault.

use super::span::{Span, tolerance};
use super::stayed_up::{failed_with, path_stayed_up};
use super::{CompareReport, NetworkMatch, is_polluted};
use crate::analyze::{IfaceReport, SessionResult};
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

/// The paths of the other clean points on the network of the session at `hit` that are each proven up
/// for nearly all of `span` ([`path_stayed_up`]), in state `Ok`. One such path is enough: a point whose
/// other path failed at that time still proves with this one that the router worked (task 0622). A path
/// with a network-caused outage in the same incident is no witness ([`failed_with`]): the comparison
/// counts it as failed.
fn fine_paths(sessions: &[SessionResult], c: &CompareReport, hit: usize, span: Span) -> Vec<(IfaceRole, PathState)> {
    let tol = tolerance(c.tolerance_s);
    let witness =
        |&(i, s): &(usize, &SessionResult)| i != hit && !is_polluted(s, sessions.len()) && same_network(c, &s.label, &sessions[hit].label);
    let up = |s| move |path: &&IfaceReport| path_stayed_up(s, path, span, tol) && !failed_with(s, path, span, tol);
    let paths = sessions.iter().enumerate().filter(witness).flat_map(|(_, s)| s.report.ifaces.iter().filter(up(s)));
    paths.filter_map(|path| path.role).map(|role| (role, PathState::Ok)).collect()
}

/// The ISP hop never decides the corrected cause: the fine paths are `Ok`, so not every path
/// failed beyond the router (`classify::verdict` names the role of the failing path). Any value
/// gives the same answer.
const ISP_HOP_DOES_NOT_DECIDE: bool = true;

/// The sessions with the episode causes that another session on the same network corrects; `None` when
/// nothing changes. A polluted observer is neither corrected nor a witness (rule M15, task 0412). The
/// rows of the comparison take no part: an episode can have a witness and no row (review 0613 r3 f1).
/// Only the episodes change: `report.incidents` and the findings keep the analyzer's values, so count
/// the incidents of the result from its episodes.
pub fn reconcile(sessions: &[SessionResult], c: &CompareReport) -> Option<Vec<SessionResult>> {
    let mut out = sessions.to_vec();
    let mut changed = false;
    for (i, s) in out.iter_mut().enumerate().filter(|(_, s)| !is_polluted(s, sessions.len())) {
        for ep in s.report.episodes.iter_mut().filter(|e| e.is_one_path_beyond_router()) {
            let fine = fine_paths(sessions, c, i, (ep.start, ep.end));
            if fine.is_empty() {
                continue;
            }
            ep.cause = classify::verdict(&[fine.as_slice(), &[(ep.role, ep.state)]].concat(), ISP_HOP_DOES_NOT_DECIDE);
            changed = true;
        }
    }
    changed.then_some(out)
}
