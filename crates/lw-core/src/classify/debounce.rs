//! The one debounce rule of a path (task 0394): `PathClassifier` and the on-time view of the live
//! hold (`run::tick::on_time`) both use it, so the shown state and the on-time state cannot drift.
//! The stall oracle keeps its own copy on purpose and checks it against this one.

use super::is_bad;
use super::limits::MIN_UNKNOWN_HOLD_TICKS;
use crate::model::PathState;

/// The debounced state of one path and its candidate.
#[derive(Clone, Copy, Debug)]
pub struct Debounce {
    current: PathState,
    /// The candidate state and the count of its ticks.
    candidate: Option<(PathState, u32)>,
    ticks: u32,
    /// The state left the startup `Unknown` once: a later `Unknown` is left by the debounce.
    started: bool,
    /// The count of mid-run `Unknown` ticks in a row, and the limit of that run.
    unknown_run: u32,
    unknown_hold: u32,
}

impl Debounce {
    /// A path in `Unknown`; `debounce_ticks` equal ticks move the state. The hold of mid-run
    /// `Unknown` ticks is [`MIN_UNKNOWN_HOLD_TICKS`] until [`Self::with_unknown_hold`] sets it.
    pub fn new(debounce_ticks: u32) -> Self {
        let (started, unknown_run, unknown_hold) = (false, 0, MIN_UNKNOWN_HOLD_TICKS);
        Self { current: PathState::Unknown, candidate: None, ticks: debounce_ticks, started, unknown_run, unknown_hold }
    }

    /// The same, with a hold of `ticks` mid-run `Unknown` ticks
    /// ([`super::limits::unknown_hold_ticks`]: from the TCP period).
    pub fn with_unknown_hold(self, ticks: u32) -> Self {
        Self { unknown_hold: ticks.max(1), ..self }
    }

    pub fn state(&self) -> PathState {
        self.current
    }

    /// One tick with the instant state `inst` and our own activity `own`. Returns the state before
    /// when the debounced state moved.
    ///
    /// While our own speed test or Wi-Fi scan runs, failures may be caused by us: an own bad tick
    /// does not move the state and resets the candidate, so a candidate does not count across our
    /// ticks (review 0316 R2-1). A recovery during our activity still counts. Leaving `Unknown` at
    /// startup needs no debounce.
    ///
    /// A mid-run `Unknown` tick (no probe measured the internet, e.g. no ping permission between
    /// TCP ticks) is no evidence: it does not move the state and keeps the candidate and its count
    /// (task 0500 f1), but only for a run of up to `unknown_hold` such ticks (task 0503). The
    /// tick at the limit moves the state to `Unknown` and clears the candidate: a host fault (every
    /// probe `fd_limit`) must not keep an outage open or add down time. That `Unknown` is left by
    /// the debounce; only the startup `Unknown` is left at the first measured tick. An own
    /// `Unknown` tick resets the candidate, as an own bad tick does, and counts in the run.
    pub fn feed(&mut self, inst: PathState, own: bool) -> Option<PathState> {
        if inst == PathState::Unknown && self.started {
            return self.not_measured(own);
        }
        self.unknown_run = 0;
        if (own && is_bad(inst)) || inst == self.current {
            self.candidate = None;
            return None;
        }
        let count = match self.candidate {
            Some((s, c)) if s == inst || self.is_recovery(s, inst) => c + 1,
            _ => 1,
        };
        if count >= self.ticks || !self.started {
            self.started = true;
            Some(self.move_to(inst))
        } else {
            self.candidate = Some((inst, count));
            None
        }
    }

    /// A mid-run `Unknown` tick ([`Self::feed`]): it holds the state up to the limit of the run.
    /// In a mid-run `Unknown` it keeps the candidate too, so a host without ping permission
    /// leaves it on its TCP ticks.
    fn not_measured(&mut self, own: bool) -> Option<PathState> {
        if own {
            self.candidate = None;
        }
        if self.current == PathState::Unknown {
            return None;
        }
        self.unknown_run += 1;
        (self.unknown_run >= self.unknown_hold).then(|| self.move_to(PathState::Unknown))
    }

    fn move_to(&mut self, to: PathState) -> PathState {
        let from = self.current;
        self.current = to;
        self.candidate = None;
        self.unknown_run = 0;
        from
    }

    /// The candidate `cand` and the tick `inst` are both good (`ok` or `degraded`) while the
    /// debounced state is bad or a mid-run `Unknown`: one recovery, so they count together (task
    /// 0343 f3; task 0505 for the mid-run `Unknown`, review 0503 r1 f1). A switch between `ok` and
    /// `degraded` is no evidence of the outage; it must not start the count of good ticks again
    /// (after a host stall it kept the stall in the paths past the settle window of the live hold;
    /// after a host fault it kept a line near the RTT limit in `unknown`). The state moves to the
    /// state of the last tick. Bad states still need `debounce_ticks` equal ticks.
    fn is_recovery(&self, cand: PathState, inst: PathState) -> bool {
        let good = |s| matches!(s, PathState::Ok | PathState::Degraded);
        !good(self.current) && good(cand) && good(inst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Debounce 1 moves on each new state; an own bad tick does not move it, an own good tick does.
    #[test]
    fn debounce_one_moves_at_once_except_on_own_bad_ticks() {
        let (ok, bad) = (PathState::Ok, PathState::LanDown);
        let mut d = Debounce::new(1);
        assert_eq!(d.feed(ok, false), Some(PathState::Unknown));
        assert_eq!(d.feed(bad, true), None, "own bad tick");
        assert_eq!(d.feed(bad, false), Some(ok));
        assert_eq!(d.feed(ok, true), Some(bad), "own good tick is a recovery");
        assert_eq!(d.state(), ok);
    }

    /// Task 0500 f1: a mid-run `Unknown` tick (no probe measured the internet, e.g. no ping
    /// permission between TCP ticks) is neutral: it does not move the state and keeps the
    /// candidate. Only at startup does the first measured tick leave `Unknown` at once.
    #[test]
    fn a_tick_not_measured_does_not_move_the_state() {
        use PathState::{Ok as O, Unknown as U, WanDown as W};
        type Moves = &'static [(usize, PathState)];
        #[rustfmt::skip]
        let rows: &[(&str, &[PathState], Moves)] = &[
            ("ok, 4 unknown, ok, 4 unknown, timeout: no move after startup", &[O, U, U, U, U, O, U, U, U, U, W], &[(0, O)]),
            ("ok, timeout, unknown, timeout, timeout: wan_down at the 3rd timeout", &[O, W, U, W, W], &[(0, O), (4, W)]),
            ("3 timeouts move the state (control)", &[O, W, W, W], &[(0, O), (3, W)]),
            ("startup unknown: the first measured tick leaves it", &[U, U, O], &[(2, O)]),
            ("an unknown tick in a recovery keeps the count", &[O, W, W, W, O, U, O, O], &[(0, O), (3, W), (7, O)]),
        ];
        for (name, ticks, want) in rows {
            let mut d = Debounce::new(3);
            let got: Vec<(usize, PathState)> =
                ticks.iter().enumerate().filter_map(|(i, &t)| d.feed(t, false).map(|_| (i, d.state()))).collect();
            assert_eq!(&got, want, "{name}: (tick, new state)");
        }
    }

    /// The ticks of a word: a letter per state (`o` ok, `d` degraded, `w` wan_down, `u` unknown),
    /// upper case for our own activity, an optional count after it. `"o w3 U2"`: ok, 3 x wan_down, 2 x own unknown.
    fn word(w: &str) -> Vec<(PathState, bool)> {
        let mut ticks = vec![];
        for t in w.split_whitespace() {
            let (c, n) = t.split_at(1);
            let state = match c.to_ascii_lowercase().as_str() {
                "o" => PathState::Ok,
                "d" => PathState::Degraded,
                "w" => PathState::WanDown,
                _ => PathState::Unknown,
            };
            let own = c.chars().all(|c| c.is_ascii_uppercase());
            ticks.extend(std::iter::repeat_n((state, own), n.parse().unwrap_or(1)));
        }
        ticks
    }

    /// Task 0503 (review 0500 r2 f1, f2): a run of mid-run `Unknown` ticks holds the state only up
    /// to the limit (10 ticks here); at the limit the state is `unknown` and the candidate is
    /// gone, so a host fault never keeps an outage open. A mid-run `unknown` is left by the
    /// debounce, not at once as at startup; `Unknown` ticks between its measured ticks keep the
    /// count. An own `Unknown` tick resets the candidate, as an own bad tick does. Good ticks that
    /// switch between `ok` and `degraded` count as one recovery out of a mid-run `unknown`, as out
    /// of a bad state (task 0505); a bad tick between them starts the count again.
    #[test]
    fn a_long_run_of_unknown_ticks_moves_the_state_to_unknown() {
        use PathState::{Ok as O, Unknown as U, WanDown as W};
        type Moves = &'static [(usize, PathState)];
        #[rustfmt::skip]
        let rows: &[(&str, Moves)] = &[
            ("o u10", &[(0, O), (10, U)]),
            ("o w3 u10", &[(0, O), (3, W), (13, U)]),
            ("o u9 o", &[(0, O)]),
            ("o w2 u10 w", &[(0, O), (12, U)]),
            ("o w U w w", &[(0, O)]),
            ("u10 o", &[(10, O)]),
            ("o u10 o3", &[(0, O), (10, U), (13, O)]),
            ("o w3 U10", &[(0, O), (3, W), (13, U)]),
            ("o u10 o u4 o u4 o", &[(0, O), (10, U), (21, O)]),
            ("o u10 o d o", &[(0, O), (10, U), (13, O)]),
            ("o u10 d o d", &[(0, O), (10, U), (13, PathState::Degraded)]),
            ("o u10 w3", &[(0, O), (10, U), (13, W)]),
            ("o u10 o w o", &[(0, O), (10, U)]),
            ("d u10 o3", &[(0, PathState::Degraded), (10, U), (13, O)]),
            ("d u10 d o d", &[(0, PathState::Degraded), (10, U), (13, PathState::Degraded)]),
        ];
        for (w, want) in rows {
            let mut d = Debounce::new(3);
            let got: Vec<(usize, PathState)> =
                word(w).into_iter().enumerate().filter_map(|(i, (t, own))| d.feed(t, own).map(|_| (i, d.state()))).collect();
            assert_eq!(&got, want, "`{w}`: (tick, new state)");
        }
    }
}
