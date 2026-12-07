//! The class of a tick on time for the live hold (task 0343): is it evidence of an outage?

use super::*;

/// What a tick on time says about the network, from the instant states of the paths that take
/// part in the verdict (not the debounced ones: those can keep a host stall for a few ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TickClass {
    /// A path without our own activity in this tick has a bad instant state: network evidence.
    Evidence,
    /// No evidence, but a path with our own activity (scan, scan tail, speed test) has a bad
    /// instant state: it can be our own doing, so it is no evidence (task 0343 D3).
    Own,
    /// No path has a bad instant state. A good tick with a bad debounced verdict (the paths still
    /// keep a stall) is good too.
    Good,
}

impl TickClass {
    /// The class with one more path: its instant state `inst` and its own activity `own`
    /// ([`PathClassifier::own_activity`]). Start from [`TickClass::Good`]; evidence wins.
    pub(super) fn with_path(self, inst: PathState, own: bool) -> Self {
        match (self, classify::is_bad(inst), own) {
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
        let class = |paths: &[(PathState, bool)]| paths.iter().fold(TickClass::Good, |c, (s, own)| c.with_path(*s, *own));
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
    }
}
