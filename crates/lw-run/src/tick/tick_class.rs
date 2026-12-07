//! The class of a tick on time for the live hold (task 0343): is it evidence of an outage?

use super::*;

/// What a tick on time says about the network, from the instant states of the paths that take
/// part in the verdict (not the debounced ones: those can keep a host stall for a few ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TickClass {
    /// A path without our own activity in this tick has a bad instant state: network evidence.
    /// A path that is not comparable (`PathState::is_comparable`: a wired path without link or
    /// address) is no evidence; the verdict leaves it out too (review 0343 r1 neon f1). When
    /// every path lacks link, the verdict names the router, and they are evidence ([`ClassOf`]).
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
        self.with_bad(classify::is_bad(inst) && inst.is_comparable(role), own)
    }

    fn with_bad(self, bad: bool, own: bool) -> Self {
        match (self, bad, own) {
            (TickClass::Evidence, ..) | (_, true, false) => TickClass::Evidence,
            (_, true, true) => TickClass::Own,
            (class, false, _) => class,
        }
    }
}

/// The class of a tick, path by path ([`ClassOf::add`] for each path that takes part in the
/// verdict). The comparable paths decide it, except when every path lacks link: then the verdict
/// names the router (`classify::verdict_of`, more than one path), and every path counts
/// (coordinator 2026-12-07, row R25).
#[derive(Clone, Copy, Debug)]
pub(super) struct ClassOf {
    comparable: TickClass,
    every: TickClass,
    paths: usize,
    all_lack_link: bool,
}

impl Default for ClassOf {
    fn default() -> Self {
        Self { comparable: TickClass::Good, every: TickClass::Good, paths: 0, all_lack_link: true }
    }
}

impl ClassOf {
    pub(super) fn add(&mut self, role: IfaceRole, inst: PathState, own: bool) {
        self.comparable = self.comparable.with_path(role, inst, own);
        self.every = self.every.with_bad(classify::is_bad(inst), own);
        self.paths += 1;
        self.all_lack_link &= inst.lacks_link();
    }

    pub(super) fn class(&self) -> TickClass {
        let router = self.paths >= classify::limits::MIN_COMPARABLE_PATHS && self.all_lack_link;
        if router { self.every } else { self.comparable }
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
        // Every path lacks link (more than one path): the router, evidence. One wired path alone
        // without link, or with an Ok path beside it: no evidence.
        let of = |paths: &[(IfaceRole, PathState)]| {
            let mut c = ClassOf::default();
            paths.iter().for_each(|(r, s)| c.add(*r, *s, false));
            c.class()
        };
        let eth = IfaceRole::Ethernet;
        assert_eq!(of(&[(eth, PathState::NoIp), (eth, PathState::LinkDown)]), TickClass::Evidence);
        assert_eq!(of(&[(eth, PathState::NoIp)]), TickClass::Good);
        assert_eq!(of(&[(eth, PathState::NoIp), (IfaceRole::Wifi, ok)]), TickClass::Good);
    }
}
