//! A one-path layer beside a concurrent session on the same network (task 0300, ADR 0010).
//!
//! One path names a layer beyond the router from its own evidence (`classify::one_path_verdict`),
//! but it cannot exclude the router or this host. When another session on the same network stayed
//! up during the episode, the router and everything beyond it worked: the episode is no "all
//! paths" outage. It gets the cause that the paths prove together, by the same rule as two paths
//! in one session (`classify::verdict`): a Wi-Fi path that failed beside a fine path is a Wi-Fi
//! fault, a wired one a wired fault.

use super::{CompareReport, CorrelatedIncident, NetworkMatch};
use crate::analyze::{Episode, SessionResult};
use crate::classify;
use crate::model::{IfaceRole, PathState};

/// The pair is on the same network: `Same` or `Likely`. `Unknown` proves nothing, so a session
/// with too few fingerprint facts disproves nothing.
fn same_network(c: &CompareReport, a: &str, b: &str) -> bool {
    c.network_matches
        .iter()
        .any(|m| ((m.a == a && m.b == b) || (m.a == b && m.b == a)) && matches!(m.match_kind, NetworkMatch::Same | NetworkMatch::Likely))
}

/// The measured paths of the sessions on the same network as `label` that stayed up during
/// `ci`, each in state `Ok`.
fn fine_paths(sessions: &[SessionResult], c: &CompareReport, ci: &CorrelatedIncident, label: &str) -> Vec<(IfaceRole, PathState)> {
    sessions
        .iter()
        .filter(|s| ci.unaffected.contains(&s.label) && same_network(c, &s.label, label))
        .flat_map(|s| s.report.ifaces.iter().filter(|i| i.ticks > 0).filter_map(|i| i.role))
        .map(|r| (r, PathState::Ok))
        .collect()
}

/// A layer beyond the router that one path named alone, in a network-caused episode. `Dns` stays:
/// `dns_down` proves that the radio carried traffic, and an answer to another host proves nothing
/// about this host's resolver, so it is no Wi-Fi fault. An episode that the host or our own load
/// explains is no network incident and stays as it is.
fn one_path_layer(ep: &Episode) -> bool {
    ep.one_path && ep.cause.is_beyond_router() && ep.is_network_caused()
}

/// The sessions with the causes that a concurrent session on the same network corrects, with
/// their incident counts moved; `None` when nothing changes. A one-path episode is one incident.
pub fn reconcile(sessions: &[SessionResult], c: &CompareReport) -> Option<Vec<SessionResult>> {
    let mut out = sessions.to_vec();
    let mut changed = false;
    for ci in &c.correlated {
        for s in out.iter_mut().filter(|s| ci.affected.contains(&s.label)) {
            let fine = fine_paths(sessions, c, ci, &s.label);
            if fine.is_empty() {
                continue;
            }
            let during = |e: &Episode| e.start <= ci.end && ci.start <= e.end;
            for ep in s.report.episodes.iter_mut().filter(|e| one_path_layer(e) && during(e)) {
                let cause = classify::verdict(&[fine.as_slice(), &[(ep.role, ep.state)]].concat(), true);
                if let Some(n) = s.report.incidents.get_mut(ep.cause.as_str()) {
                    *n = n.saturating_sub(1);
                }
                *s.report.incidents.entry(cause.as_str().to_string()).or_default() += 1;
                ep.cause = cause;
                changed = true;
            }
        }
    }
    changed.then_some(out)
}
