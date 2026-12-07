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
        let bad = classify::is_bad(inst) && inst.is_comparable(role);
        match (self, bad, own) {
            (TickClass::Evidence, ..) | (_, true, false) => TickClass::Evidence,
            (_, true, true) => TickClass::Own,
            (class, false, _) => class,
        }
    }
}

/// The class of a tick, path by path ([`ClassOf::add`] for each path that takes part in the
/// verdict). The comparable paths decide it, except when every path lacks link: then the verdict
/// names the router (`classify::lost_link_on_every_path`), and every path counts (coordinator
/// 2026-12-07, row R25). That verdict needs every path, so one path under our own activity makes
/// the tick own, never evidence (review 0343 r2 neon f4, row R28).
#[derive(Clone, Copy, Debug)]
pub(super) struct ClassOf {
    comparable: TickClass,
    /// A path under our own activity has a bad instant state.
    own_bad: bool,
    paths: usize,
    all_lack_link: bool,
}

impl Default for ClassOf {
    fn default() -> Self {
        Self { comparable: TickClass::Good, own_bad: false, paths: 0, all_lack_link: true }
    }
}

impl ClassOf {
    pub(super) fn add(&mut self, role: IfaceRole, inst: PathState, own: bool) {
        self.comparable = self.comparable.with_path(role, inst, own);
        self.own_bad |= own && classify::is_bad(inst);
        self.paths += 1;
        self.all_lack_link &= inst.lacks_link();
    }

    pub(super) fn class(&self) -> TickClass {
        if !classify::lost_link_on_every_path(self.paths, self.all_lack_link) {
            return self.comparable;
        }
        if self.own_bad { TickClass::Own } else { TickClass::Evidence }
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
        let of = |paths: &[(IfaceRole, PathState, bool)]| {
            let mut c = ClassOf::default();
            paths.iter().for_each(|(r, s, own)| c.add(*r, *s, *own));
            c.class()
        };
        let (eth, wifi) = (IfaceRole::Ethernet, IfaceRole::Wifi);
        assert_eq!(of(&[(eth, PathState::NoIp, false), (eth, PathState::LinkDown, false)]), TickClass::Evidence);
        assert_eq!(of(&[(eth, PathState::NoIp, false)]), TickClass::Good);
        assert_eq!(of(&[(eth, PathState::NoIp, false), (wifi, ok, false)]), TickClass::Good);
        // Review 0343 r2 neon f4: one path lost link under our own scan: own, not evidence.
        assert_eq!(of(&[(eth, PathState::NoIp, false), (wifi, PathState::LinkDown, true)]), TickClass::Own);
    }
}
