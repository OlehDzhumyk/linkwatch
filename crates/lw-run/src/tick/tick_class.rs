//! The class of a tick on time for the live hold (task 0343): is it evidence of an outage?

use super::*;

/// What a tick on time says about the network, from the instant states of the paths that take
/// part in the verdict (not the debounced ones: those can keep a host stall for a few ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TickClass {
    /// A path without our own activity in this tick has a bad instant state: network evidence.
    /// A path that is not comparable (`PathState::is_comparable`: a wired path without link or
    /// address) is no evidence; the verdict leaves it out too (review 0343 r1 neon f1).
    Evidence,
    /// No evidence, but a path with our own activity (scan, scan tail, speed test) has a bad
    /// instant state: it can be our own doing, so it is no evidence (task 0343 D3).
    Own,
    /// No path has a bad instant state. A good tick with a bad debounced verdict (the paths still
    /// keep a stall) is good too.
    Good,
}

impl TickClass {
    /// The class with one more path: its role, its instant state `inst` and its own activity
    /// `own` ([`PathClassifier::own_activity`]). Start from [`TickClass::Good`]; evidence wins.
    pub(super) fn with_path(self, role: IfaceRole, inst: PathState, own: bool) -> Self {
        let bad = classify::is_bad(inst) && inst.is_comparable(role);
        match (self, bad, own) {
            (TickClass::Evidence, ..) | (_, true, false) => TickClass::Evidence,
            (_, true, true) => TickClass::Own,
            (class, false, _) => class,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_path_without_our_own_activity_is_evidence() {
        let (bad, ok) = (PathState::LanDown, PathState::Ok);
        let class = |paths: &[(PathState, bool)]| paths.iter().fold(TickClass::Good, |c, (s, own)| c.with_path(IfaceRole::Wifi, *s, *own));
        let rows = [
            (vec![(ok, false), (ok, true)], TickClass::Good),
            (vec![(PathState::Degraded, false), (PathState::Unknown, false)], TickClass::Good),
            (vec![(bad, true), (ok, false)], TickClass::Own),
            (vec![(bad, true), (bad, false)], TickClass::Evidence),
            (vec![(bad, false), (bad, true)], TickClass::Evidence),
            (vec![(ok, false), (PathState::WanDown, false)], TickClass::Evidence),
        ];
        for (paths, want) in rows {
            assert_eq!(class(&paths), want, "{paths:?}");
        }
        // A wired path without link or address is not comparable: no evidence. A Wi-Fi path
        // without them is a Wi-Fi failure.
        for no_link in [PathState::NoIp, PathState::LinkDown] {
            assert_eq!(TickClass::Good.with_path(IfaceRole::Ethernet, no_link, false), TickClass::Good, "{no_link:?}");
            assert_eq!(TickClass::Good.with_path(IfaceRole::Wifi, no_link, false), TickClass::Evidence, "{no_link:?}");
        }
    }
}
