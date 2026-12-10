//! The on-time view of one path (task 0371, `docs/design/0371-stall-hold.md` section 3, "shadow
//! debounce"): the debounce rule of `PathClassifier` ([`classify::Debounce`]), fed with the
//! ticks on time only. A path that late ticks alone made bad in its real debounced state is good
//! here. The proof gate ([`super::proof_gate::ProofGate`]) reads the verdict of these states.

use super::*;

/// The debounced state of a path over its ticks on time.
#[derive(Clone, Copy, Debug)]
pub(super) struct OnTimePath(classify::Debounce);

impl OnTimePath {
    /// `unknown_hold`: the hold of mid-run `Unknown` ticks, as in `PathClassifier`.
    pub(super) fn new(debounce_ticks: u32, unknown_hold: u32) -> Self {
        Self(classify::Debounce::new(debounce_ticks).with_unknown_hold(unknown_hold))
    }

    pub(super) fn state(&self) -> PathState {
        self.0.state()
    }

    /// One tick of the path: its instant state `inst`, our own activity on it `own`
    /// ([`PathClassifier::own_activity`]) and the lateness of the host (`late`,
    /// [`Late::host_late`]). A late tick is skipped, a late good tick too (spec question 5: the
    /// answer came, but not on time). The rest is the one rule of `PathClassifier::feed`
    /// ([`classify::Debounce`], task 0394).
    pub(super) fn feed(&mut self, inst: PathState, own: bool, late: bool) {
        if late {
            return;
        }
        self.0.feed(inst, own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Late ticks are skipped: two late bad ticks and one bad tick on time do not make it bad
    /// with debounce 3; three bad ticks on time do. A late good tick does not count in the
    /// recovery either. (The debounce rule itself is tested in `classify::Debounce`.)
    #[test]
    fn late_ticks_do_not_move_the_on_time_state() {
        let (ok, bad) = (PathState::Ok, PathState::LanDown);
        let mut p = OnTimePath::new(3, classify::limits::MIN_UNKNOWN_HOLD_TICKS);
        p.feed(ok, false, false);
        for (inst, late) in [(bad, true), (bad, true), (bad, false)] {
            p.feed(inst, false, late);
        }
        assert_eq!(p.state(), ok, "one bad tick on time");
        p.feed(bad, false, false);
        p.feed(bad, false, false);
        assert_eq!(p.state(), bad, "three bad ticks on time");
        for (inst, late) in [(ok, false), (ok, false), (ok, true)] {
            p.feed(inst, false, late);
        }
        assert_eq!(p.state(), bad, "a late good tick does not count");
        p.feed(ok, false, false);
        assert_eq!(p.state(), ok, "three good ticks on time");
    }

    /// Our own bad tick reaches the debounce (review 0403 r2 f3): it does not count and resets
    /// the candidate, so two bad ticks before it and two after it do not make the path bad.
    #[test]
    fn an_own_bad_tick_on_time_resets_the_candidate() {
        let (ok, bad) = (PathState::Ok, PathState::LanDown);
        let mut p = OnTimePath::new(3, classify::limits::MIN_UNKNOWN_HOLD_TICKS);
        for (inst, own) in [(ok, false), (bad, false), (bad, false), (bad, true), (bad, false), (bad, false)] {
            p.feed(inst, own, false);
        }
        assert_eq!(p.state(), ok, "2 bad, 1 own bad, 2 bad");
        p.feed(bad, false, false);
        assert_eq!(p.state(), bad, "3 bad ticks after our own tick");
    }
}
