//! Grades the main host suspect against the incident: how many seconds the host explains, the
//! attribution, the flip hint and the confidence. Only runs when a host suspect applies.

use super::candidates::{Candidate, secs};
use super::network::NetworkSignals;
use super::{Attribution, Confidence, IncidentFacts, Msg, Strength, Suspect, limits};

/// How much of the incident the host explains, after the independent evidence is applied.
pub(super) struct HostShare {
    pub host_s: f64,
    /// Independent evidence contradicts the main suspect.
    pub counter: bool,
    /// Our own speed test provoked the incident but the network failed under that load.
    pub load_incident: bool,
}

/// The graded split of the incident between the host and the network.
pub(super) struct Grade {
    pub attribution: Attribution,
    pub host_s: f64,
    pub network_s: f64,
}

/// Strongest suspect first; among equals the one that explains more.
pub(super) fn main_suspect(cands: &[Candidate]) -> Option<&Candidate> {
    cands.iter().max_by(|a, b| a.strength.cmp(&b.strength).then(a.explains_s.total_cmp(&b.explains_s)))
}

pub(super) fn host_share(cands: &[Candidate], main: &Candidate, net: &NetworkSignals, d: f64) -> HostShare {
    // Only suspects that independent evidence does not contradict count towards `host_s`.
    let ok_s = cands.iter().filter(|c| !net.contradicts(c)).map(|c| c.explains_s).fold(0.0, f64::max).min(d);
    let counter = net.contradicts(main);
    let load_incident = counter && main.suspect == Suspect::SpeedTest;
    // If the main suspect is contradicted, its own value still decides the grade (it is the
    // strongest hint), and is reported only as far as it leaves the network at least one tick.
    let host_s = if counter { ok_s.max(main.explains_s.min(d)) } else { ok_s };
    HostShare { host_s, counter, load_incident }
}

fn initial_attribution(main: &Candidate, share: &HostShare, d: f64) -> Attribution {
    let r = share.host_s / d;
    if share.counter {
        if share.load_incident || (main.strength >= Strength::Strong && r >= limits::MIXED_RATIO) {
            Attribution::HostAndNetwork
        } else {
            Attribution::NetworkDespiteHost
        }
    } else if covers(main, share.host_s, d) {
        if main.strength >= Strength::Strong { Attribution::ObserverConfirmed } else { Attribution::ObserverLikely }
    } else if r >= limits::MIXED_RATIO {
        Attribution::HostAndNetwork
    } else {
        Attribution::NetworkDespiteHost
    }
}

/// Whether the host share covers the outage: at least [`limits::OBSERVER_RATIO`] of it. A suspend
/// and a driver reset have a hard bound ([`limits::SUSPEND_RECOVER_MAX_S`],
/// [`limits::DRIVER_RESET_RECOVER_MAX_S`]): they cover only the whole outage, so no second past
/// the bound is hidden as the observer's (tasks 0496, 0502).
fn covers(main: &Candidate, host_s: f64, d: f64) -> bool {
    let bounded = matches!(main.suspect, Suspect::Suspend | Suspect::DriverReset);
    if bounded { host_s >= d - 1e-9 } else { host_s / d >= limits::OBSERVER_RATIO }
}

pub(super) fn grade(main: &Candidate, share: &HostShare, d: f64, t: f64) -> Grade {
    let host_s = share.host_s;
    let mut attribution = initial_attribution(main, share, d);
    let mixed_host_s = if share.counter && !share.load_incident { host_s.min((d - t).max(0.0)) } else { host_s };
    if attribution == Attribution::HostAndNetwork && mixed_host_s <= 0.0 {
        attribution = Attribution::NetworkDespiteHost;
    }
    let (host_s, network_s) = match attribution {
        Attribution::Network | Attribution::NetworkDespiteHost | Attribution::Inconclusive => (host_s, d),
        // A load incident: our speed test provoked it, but the network really failed under
        // that load, so the whole outage also counts for the network.
        Attribution::HostAndNetwork if share.load_incident => (host_s, d),
        Attribution::HostAndNetwork => (mixed_host_s, (d - mixed_host_s).max(0.0)),
        Attribution::ObserverLikely | Attribution::ObserverConfirmed => (d, 0.0),
    };
    Grade { attribution, host_s, network_s }
}

/// What would change the result.
pub(super) fn flip_msg(attribution: Attribution, main: &Candidate, network_s: f64) -> Option<Msg> {
    match attribution {
        Attribution::ObserverConfirmed | Attribution::ObserverLikely => Some(if main.iface_only {
            crate::msg!(
                "a_flip_other_path",
                "If another path or the router log had failed at the same time, this would be a network fault."
            )
        } else {
            crate::msg!("a_flip_router_log", "If the router log showed an event at this time, this would be a network fault.")
        }),
        Attribution::HostAndNetwork => {
            Some(crate::msg!("a_flip_mixed", "Without the host effect the outage would still last about {s} s.", s = secs(network_s)))
        }
        Attribution::NetworkDespiteHost | Attribution::Network | Attribution::Inconclusive => None,
    }
}

/// Confidence of an observer result. The main suspect is not contradicted here. Strong or
/// confirmed and covering the whole outage, with a comparable path that stayed fine: high.
/// Strong otherwise: medium.
pub(super) fn observer_confidence(f: &IncidentFacts, main: &Candidate, d: f64) -> Confidence {
    let covers = main.explains_s >= d - 1e-9;
    let path_fine = f.comparable_paths > 0 && f.other_failed.is_empty();
    if main.strength < Strength::Strong {
        Confidence::Low
    } else if covers && path_fine {
        Confidence::High
    } else {
        Confidence::Medium
    }
}
