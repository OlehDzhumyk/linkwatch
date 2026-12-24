//! The cross-path verdict: which paths take part, and what their states together name. The live
//! loop and the offline analyzer both call these rules.

use super::{GatewayEvidence, is_bad, is_no_link, limits, one_path_verdict};
use crate::model::{IfaceRole, PathState, Verdict};

/// Whether a path takes part in the cross-path verdict at `at`. `last_carrier` is the last time
/// the path had carrier (`None`: never in this run, so it takes no part). A path with carrier
/// takes part, and so does Wi-Fi without it. A wired path without carrier takes part only for
/// [`limits::WIRED_LINK_LOSS_WINDOW_S`] after it lost carrier. The live loop and the offline
/// analyzer both use this rule.
pub fn takes_part_in_verdict(
    role: IfaceRole,
    carrier: bool,
    last_carrier: Option<chrono::DateTime<chrono::Utc>>,
    at: chrono::DateTime<chrono::Utc>,
) -> bool {
    carrier || last_carrier.is_some_and(|last| role == IfaceRole::Wifi || (at - last).num_seconds() <= limits::WIRED_LINK_LOSS_WINDOW_S)
}

/// One path in the cross-path verdict: its role, its debounced state and the evidence of its
/// current episode ([`GatewayEvidence`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VerdictPath {
    pub role: IfaceRole,
    pub state: PathState,
    pub gateway: GatewayEvidence,
    /// This tick of the path does not show if the path works ([`super::is_blind`]): `state` is only
    /// what the debounce holds from before.
    pub blind: bool,
}

impl VerdictPath {
    /// A path without evidence: it proves no layer beyond the router.
    pub fn new(role: IfaceRole, state: PathState) -> Self {
        Self { role, state, gateway: GatewayEvidence::NONE, blind: false }
    }
}

/// The paths that count in the verdict. A blind path that held a good state is no witness when
/// another path fails: nobody knows if it still works, and "Ethernet is good" would put the fault
/// on the Wi-Fi (docs/design/platform-signals.md 5.1 rule 4). A blind path with a held failure
/// stays: its outage was measured, and the hold keeps it open (rule 3).
fn witnesses(paths: &[VerdictPath]) -> Vec<VerdictPath> {
    let failing = paths.iter().any(|p| p.state.is_comparable(p.role) && is_bad(p.state));
    paths.iter().filter(|p| !(failing && p.blind && !is_bad(p.state))).copied().collect()
}

/// [`verdict_of`] for paths without evidence: one failing path alone is `SinglePath`, and paths
/// that all fail beyond the first link are `RouterOrBeyond`.
pub fn verdict(states: &[(IfaceRole, PathState)], isp_known: bool) -> Verdict {
    let paths: Vec<VerdictPath> = states.iter().map(|(r, s)| VerdictPath::new(*r, *s)).collect();
    verdict_of(&paths, isp_known)
}

/// More than one path takes part (`paths`), and every one of them lacks link or address
/// (`all_lack_link`): the router itself. The one rule for the cross-path verdict
/// ([`verdict_of`]) and for the class of a live tick (task 0343).
pub fn lost_link_on_every_path(paths: usize, all_lack_link: bool) -> bool {
    paths >= limits::MIN_COMPARABLE_PATHS && all_lack_link
}

/// Exactly one path takes part in the verdict ([`PathState::is_comparable`]): a layer of the
/// verdict comes from that path alone, and the router itself is not excluded (ADR 0010).
pub fn one_path(paths: &[VerdictPath]) -> bool {
    witnesses(paths).iter().filter(|p| p.state.is_comparable(p.role)).count() == limits::ONE_PATH_COUNT
}

/// Cross-path verdict from the debounced states of all monitored interfaces. The live loop and
/// the offline analyzer (stage `cross_path`) both call it, so one rule decides both.
/// A wired path without link or address (cable not plugged) cannot be compared, so it is left
/// out of the cross-path verdict. A Wi-Fi path without link or address (disassociated, no DHCP)
/// is a Wi-Fi failure and counts as bad.
///
/// `Mixed` means that the paths fail at the same time but at different layers, so no single layer
/// explains them: some paths are bad and some are fine on *both* roles, or every path is bad but
/// the deepest failures differ (for example `LanDown` on one path and `WanDown` on another).
///
/// Paths that all fail at the ISP hop or beyond name a layer only with the proof of at least one
/// of them, or of the paths behind one router together, that the router answered ([`Beyond`],
/// ADR 0027); without it, `RouterOrBeyond`.
///
/// One failing path left alone names a layer only with the evidence of its episode (`alone`).
///
/// A path whose link nobody read and whose probes fail is no witness ([`witnesses`]).
pub fn verdict_of(paths: &[VerdictPath], isp_known: bool) -> Verdict {
    let paths = &witnesses(paths)[..];
    // Every path lost link at the same time (more than one path): the router itself.
    if lost_link_on_every_path(paths.len(), paths.iter().all(|p| p.state.lacks_link())) {
        return Verdict::RouterProblem;
    }
    let known: Vec<&VerdictPath> = paths.iter().filter(|p| p.state.is_comparable(p.role)).collect();
    if known.is_empty() {
        return Verdict::Unknown;
    }
    if !known.iter().any(|p| is_bad(p.state)) {
        return Verdict::AllOk;
    }
    if known.len() < limits::MIN_COMPARABLE_PATHS {
        return alone(known[0], paths, isp_known);
    }
    compared(&known, isp_known)
}

/// Every known path fails at the ISP hop or beyond (`isp_down`, `wan_down`), and there are at
/// least two of them. The one place that chooses the paths that name the layer, live and in the report
/// (ADR 0027). A short outage says nothing about the rest of a longer one, so both choices look at the
/// longest outage: the most counted bad ticks.
struct Beyond<'a> {
    /// Each path has the proof alone that the router answered
    /// ([`GatewayEvidence::proves_router_reached_beside_another`]).
    all_proven: bool,
    /// The paths with the proof alone. When none of them has the longest outage, only those whose router
    /// answers cover it ([`GatewayEvidence::covers`], task 0819).
    proven: Vec<&'a VerdictPath>,
    /// The paths that have the proof only with the answers of the other paths behind their router
    /// ([`GatewayEvidence::proves_router_reached_together`], task 0816). Empty when none of them has the
    /// longest outage.
    together: Vec<&'a VerdictPath>,
}

impl<'a> Beyond<'a> {
    /// `None` when a known path is fine or fails at another place.
    fn of(known: &[&'a VerdictPath]) -> Option<Self> {
        let beyond =
            known.len() >= limits::MIN_COMPARABLE_PATHS && known.iter().all(|p| matches!(p.state, PathState::IspDown | PathState::WanDown));
        beyond.then(|| {
            let (mut proven, rest): (Vec<_>, Vec<_>) =
                known.iter().copied().partition(|p| p.gateway.proves_router_reached_beside_another());
            let all_proven = rest.is_empty();
            let most = known.iter().map(|p| p.gateway.bad_ticks).max();
            let is_longest = |p: &&VerdictPath| Some(p.gateway.bad_ticks) == most;
            if !proven.iter().any(is_longest) {
                proven.retain(|p| known.iter().filter(|o| is_longest(o)).all(|o| p.gateway.covers(&o.gateway)));
            }
            let mut together: Vec<_> = rest.into_iter().filter(|p: &&VerdictPath| p.gateway.proves_router_reached_together()).collect();
            if !together.iter().any(is_longest) {
                together.clear();
            }
            Beyond { all_proven, proven, together }
        })
    }

    /// Only the paths with the proof tell the line from the internet: a path without it can fail
    /// at the router. Without such a path, the paths with the proof together tell it.
    ///
    /// The layer comes from the ISP hop on these paths. A path on which the hop has no result (its probe
    /// failed on the host) says nothing ([`GatewayEvidence::hop_spoke`]); when no path says a thing, the
    /// line and the internet are not separated. The same holds when the hop was not known in most of
    /// the outage (`isp_known`): a first answer at its end says nothing about the time before.
    ///
    /// With the proof alone, one silent hop is the line. With the proof together, an answer on one path
    /// shows that the line works, so a silent hop on another one is no fact of the line.
    fn verdict(&self, isp_known: bool) -> Verdict {
        let hop_silent = |paths: &[&VerdictPath]| paths.iter().any(|p| p.state == PathState::IspDown);
        let hop_spoke = |paths: &[&VerdictPath]| paths.iter().any(|p| p.state == PathState::WanDown && p.gateway.hop_spoke());
        if !self.proven.is_empty() {
            beyond_router(hop_silent(&self.proven), isp_known && hop_spoke(&self.proven))
        } else if !self.together.is_empty() {
            let spoke = hop_spoke(&self.together);
            beyond_router(hop_silent(&self.together) && !spoke, isp_known && spoke)
        } else {
            Verdict::RouterOrBeyond
        }
    }

    /// The paths name a layer, but not each of them has the proof alone.
    fn in_part(&self) -> bool {
        !self.all_proven && !(self.proven.is_empty() && self.together.is_empty())
    }
}

/// The paths name a layer beyond the router, but not each of them has the proof alone that the router
/// answered (some have it, or the paths have it together): no text says that all paths reached the router (ADR 0027).
pub fn part_proven(paths: &[VerdictPath]) -> bool {
    let paths = witnesses(paths);
    let known: Vec<&VerdictPath> = paths.iter().filter(|p| p.state.is_comparable(p.role)).collect();
    Beyond::of(&known).is_some_and(|b| b.in_part())
}

/// The verdict of one failing path `p` with no other path to compare ([`one_path_verdict`]). A
/// wired path without link among `paths` took part all the same: the caller passes it only
/// within [`limits::WIRED_LINK_LOSS_WINDOW_S`] of its carrier loss ([`takes_part_in_verdict`]).
/// A cable that lost link with the outage witnesses against the router, so the one path is no
/// proof of a layer beyond it: `SinglePath`.
fn alone(p: &VerdictPath, paths: &[VerdictPath], isp_known: bool) -> Verdict {
    if paths.iter().any(|o| is_no_link(o.role, o.state)) { Verdict::SinglePath } else { one_path_verdict(p.state, p.gateway, isp_known) }
}

/// The verdict of two or more known paths, at least one of them bad.
fn compared(known: &[&VerdictPath], isp_known: bool) -> Verdict {
    let bad: Vec<_> = known.iter().filter(|p| is_bad(p.state)).collect();
    if bad.len() < known.len() {
        let wifi_bad = bad.iter().any(|p| p.role == IfaceRole::Wifi);
        let wired_bad = bad.iter().any(|p| p.role != IfaceRole::Wifi);
        return match (wifi_bad, wired_bad) {
            (true, false) => Verdict::WifiProblem,
            (false, true) => Verdict::WiredProblem,
            // Both kinds of path fail while a third one is fine: no role is the culprit.
            _ => Verdict::Mixed,
        };
    }
    // Every path is bad: find where it breaks, using the deepest common failure.
    let all = |f: &dyn Fn(PathState) -> bool| bad.iter().all(|p| f(p.state));
    if all(&|s| s == PathState::DnsDown) {
        return Verdict::Dns;
    }
    if all(&|s| matches!(s, PathState::LanDown | PathState::LinkDown | PathState::NoIp)) {
        // If even the cable cannot reach the router, the router (or its LAN side) is the problem.
        return Verdict::RouterProblem;
    }
    if let Some(beyond) = Beyond::of(known) {
        return beyond.verdict(isp_known);
    }
    // The failures sit at different layers (router side, ISP side, DNS, ...).
    Verdict::Mixed
}

/// The failure lies beyond the router. Only the ISP hop tells the line
/// from the internet: seen down on one path with the proof (`isp_down`), the line; seen and answering
/// (`isp_known`), the internet; never seen, or without a result, neither can be named (ADR 0009).
pub(super) fn beyond_router(isp_down: bool, isp_known: bool) -> Verdict {
    if isp_down {
        Verdict::LineProblem
    } else if isp_known {
        Verdict::InternetProblem
    } else {
        Verdict::UpstreamProblem
    }
}
