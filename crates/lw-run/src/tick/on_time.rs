//! The on-time view of one path (task 0371, `docs/design/0371-stall-hold.md` section 3, "shadow
//! debounce"): the debounce rule of `PathClassifier`, fed with the ticks on time only. A path that
//! late ticks alone made bad in its real debounced state is good here. The proof gate
//! ([`super::proof_gate::ProofGate`]) reads the verdict of these states.

use super::*;

/// The debounced state of a path over its ticks on time.
#[derive(Clone, Copy, Debug)]
pub(super) struct OnTimePath {
    current: PathState,
    /// The candidate state and the count of its ticks.
    candidate: Option<(PathState, u32)>,
    debounce: u32,
}

impl OnTimePath {
    pub(super) fn new(debounce_ticks: u32) -> Self {
        Self { current: PathState::Unknown, candidate: None, debounce: debounce_ticks }
    }

    pub(super) fn state(&self) -> PathState {
        self.current
    }

    /// One tick of the path: its instant state `inst`, our own activity on it `own`
    /// ([`PathClassifier::own_activity`]) and the lateness of the host (`late`,
    /// [`Late::host_late`]). A late tick is skipped, a late good tick too (spec question 5: the
    /// answer came, but not on time). The rest is the rule of `PathClassifier::feed`: an own bad
    /// tick resets the candidate, `debounce` equal bad ticks move the state, and good ticks
    /// (`ok`, `degraded`) count together as one recovery.
    pub(super) fn feed(&mut self, inst: PathState, own: bool, late: bool) {
        if late {
            return;
        }
        if (own && classify::is_bad(inst)) || inst == self.current {
            self.candidate = None;
            return;
        }
        let good = |s| matches!(s, PathState::Ok | PathState::Degraded);
        let count = match self.candidate {
            Some((s, c)) if s == inst || (classify::is_bad(self.current) && good(s) && good(inst)) => c + 1,
            _ => 1,
        };
        // Leaving Unknown at startup needs no debounce (as `PathClassifier`).
        if count >= self.debounce || self.current == PathState::Unknown {
            self.current = inst;
            self.candidate = None;
        } else {
            self.candidate = Some((inst, count));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The on-time state follows the debounce rule and skips late ticks: two late bad ticks and
    /// one bad tick on time do not make it bad with debounce 3; three bad ticks on time do.
    #[test]
    fn late_ticks_do_not_move_the_on_time_state() {
        let (ok, bad) = (PathState::Ok, PathState::LanDown);
        let mut p = OnTimePath::new(3);
        p.feed(ok, false, false);
        for (inst, late) in [(bad, true), (bad, true), (bad, false)] {
            p.feed(inst, false, late);
        }
        assert_eq!(p.state(), ok, "one bad tick on time");
        p.feed(bad, false, false);
        p.feed(bad, false, false);
        assert_eq!(p.state(), bad, "three bad ticks on time");
        // An own bad tick resets a candidate; good ticks of both kinds count as one recovery.
        p.feed(ok, false, false);
        p.feed(bad, true, false);
        p.feed(ok, false, false);
        p.feed(PathState::Degraded, false, false);
        assert_eq!(p.state(), bad, "the own tick reset the count");
        p.feed(ok, false, true);
        assert_eq!(p.state(), bad, "a late good tick does not count");
        p.feed(ok, false, false);
        assert_eq!(p.state(), ok, "a late good tick is skipped, not counted");
    }
}
