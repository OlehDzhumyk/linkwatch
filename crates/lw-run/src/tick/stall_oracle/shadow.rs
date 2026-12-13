//! The on-time view of each tick (spec "Definitions"): the shadow debounce (the debounce rule of
//! `PathClassifier`, fed with the ticks on time only), the stall flag (`clean`), and the counts of
//! evidence ticks and late ticks. The oracle (P3, P4) and the candidate rule read the same facts.

use super::head::{PathSeen, Seen};
use super::*;

/// The on-time view of one tick.
#[derive(Clone, Copy, Debug)]
pub(super) struct OnTime {
    /// No late tick since the last `d` good ticks on time in a row, and none in this tick.
    pub(super) clean: bool,
    /// The verdict of the shadow states.
    pub(super) shadow: Verdict,
    /// The shadow verdict fails for `min_outage_s` or more (across layer changes).
    pub(super) long: bool,
    /// Evidence ticks outnumber late ticks since the shadow verdict started to fail.
    pub(super) run: bool,
    /// Evidence ticks outnumber late ticks in the last `min_outage_s` ticks.
    pub(super) recent: bool,
    /// The verdict of the real debounced states and of the instant states (simpler rules only).
    pub(super) of_tick: Verdict,
    pub(super) instant: Verdict,
}

impl OnTime {
    /// `Proof(t, x)`: the on-time ticks prove the failing verdict `x`.
    pub(super) fn proves(&self, x: Verdict) -> bool {
        self.shadow == x && self.long && (self.run || self.recent)
    }
}

/// The debounce rule of `PathClassifier::feed` (own activity included) for one path: an
/// independent copy of `classify::Debounce` on purpose (spec section 7: the oracle does not trust
/// the code it judges). The test below fails when the two differ on the small sweep (task 0394).
#[derive(Clone, Copy)]
struct Debounce {
    current: PathState,
    candidate: Option<(PathState, u32)>,
}

impl Debounce {
    fn feed(&mut self, inst: PathState, own: bool, d: u32) {
        if own && classify::is_bad(inst) {
            self.candidate = None;
            return;
        }
        if inst == self.current {
            self.candidate = None;
            return;
        }
        let good = |s| matches!(s, PathState::Ok | PathState::Degraded);
        // `Debounce::is_recovery` asks `!good(current)`: it also counts a recovery out of `Unknown`
        // in mid-run. This copy leaves `Unknown` at once (below), so `is_bad(current)` is the same
        // test on its words (task 0505 r1 f4).
        let count = match self.candidate {
            Some((s, c)) if s == inst || (classify::is_bad(self.current) && good(s) && good(inst)) => c + 1,
            _ => 1,
        };
        if count >= d || self.current == PathState::Unknown {
            self.current = inst;
            self.candidate = None;
        } else {
            self.candidate = Some((inst, count));
        }
    }
}

/// The class of a tick from its paths, every one taking part: an independent copy of `ClassOf` on
/// purpose, as [`Debounce`]. The test below fails when the two differ on the small sweep.
fn class_of(paths: &[PathSeen]) -> TickClass {
    let (mut comparable, mut own_bad, mut all_lack_link) = (TickClass::Good, false, true);
    for p in paths {
        let bad = classify::is_bad(p.inst) && p.inst.is_comparable(p.role);
        comparable = match (comparable, bad, p.own) {
            (TickClass::Evidence, ..) | (_, true, false) => TickClass::Evidence,
            (_, true, true) => TickClass::Own,
            (class, false, _) => class,
        };
        own_bad |= p.own && classify::is_bad(p.inst);
        all_lack_link &= p.inst.lacks_link();
    }
    if !classify::lost_link_on_every_path(paths.len(), all_lack_link) {
        return comparable;
    }
    if own_bad { TickClass::Own } else { TickClass::Evidence }
}

/// The on-time view over a run, tick by tick.
pub(super) struct ShadowTrack {
    paths: [Debounce; 2],
    d: u32,
    min: usize,
    /// A late tick came, and `d` good ticks on time in a row have not followed it yet.
    stalled: bool,
    good_in_row: u32,
    /// The first tick of the current failing run of the shadow verdict.
    start: Option<usize>,
    /// The counts of evidence ticks on time and of late ticks before each tick (prefix sums).
    evidence: Vec<u32>,
    late: Vec<u32>,
}

impl ShadowTrack {
    pub(super) fn new(d: u32, min_outage_s: u64) -> Self {
        let path = Debounce { current: PathState::Unknown, candidate: None };
        let min = usize::try_from(min_outage_s).unwrap_or(usize::MAX);
        Self { paths: [path; 2], d, min, stalled: false, good_in_row: 0, start: None, evidence: vec![0], late: vec![0] }
    }

    /// Tick `i` (warm-up included; call it for every tick in order).
    pub(super) fn step(&mut self, seen: &Seen, i: usize) -> OnTime {
        self.count(seen.late, class_of(&seen.paths));
        if !seen.late {
            for (path, p) in self.paths.iter_mut().zip(&seen.paths) {
                path.feed(p.inst, p.own, self.d);
            }
        }
        let [a, b] = seen.paths;
        let shadow = classify::verdict(&[(a.role, self.paths[0].current), (b.role, self.paths[1].current)], false);
        let instant = classify::verdict(&[(a.role, a.inst), (b.role, b.inst)], false);
        self.start = if LiveVerdict::new(shadow, false).failing() { Some(self.start.unwrap_or(i)) } else { None };
        let long = self.start.is_some_and(|s| i - s >= self.min);
        let run = self.start.is_some_and(|s| self.more_evidence(s, i));
        let recent = self.more_evidence((i + 1).saturating_sub(self.min), i);
        OnTime { clean: !self.stalled, shadow, long, run, recent, of_tick: seen.of_tick.verdict, instant }
    }

    fn count(&mut self, late: bool, class: TickClass) {
        let evidence = !late && class == TickClass::Evidence;
        let (e, l) = (self.evidence.last().copied().unwrap_or(0), self.late.last().copied().unwrap_or(0));
        self.evidence.push(e + u32::from(evidence));
        self.late.push(l + u32::from(late));
        if late {
            self.stalled = true;
            self.good_in_row = 0;
        } else if class == TickClass::Good {
            self.good_in_row += 1;
            self.stalled &= self.good_in_row < self.d;
        } else {
            self.good_in_row = 0;
        }
    }

    /// Evidence ticks outnumber late ticks in the ticks `from..=to`.
    fn more_evidence(&self, from: usize, to: usize) -> bool {
        self.evidence[to + 1] - self.evidence[from] > self.late[to + 1] - self.late[from]
    }
}

#[cfg(test)]
mod tests {
    use super::super::{head::drive, small};
    use super::*;

    /// CI (tasks 0394, 0392): on every input of the small sweep, the oracle copies give the class
    /// of `ClassOf` on every tick, and the state of `classify::Debounce` on every tick on time of
    /// every path. So an edit of one copy alone fails.
    #[test]
    fn the_oracle_debounce_is_the_classifier_debounce() {
        let space = small();
        let mut bad = Vec::new();
        for d in &space.ds {
            for c in space.mins.iter().flat_map(|min| space.cases(*d, *min)) {
                let mut copy = [Debounce { current: PathState::Unknown, candidate: None }; 2];
                let mut real = [classify::Debounce::new(c.d); 2];
                let seen = drive(&c.ticks, c.d, c.min).0;
                for (i, s) in seen.iter().enumerate() {
                    if class_of(&s.paths) != s.class {
                        bad.push(format!("d={} `{}` @{i}: class {:?} {:?}", c.d, show(&c.ticks), class_of(&s.paths), s.class));
                    }
                }
                for (i, s) in seen.iter().enumerate().filter(|(_, s)| !s.late) {
                    for ((copy, real), p) in copy.iter_mut().zip(real.iter_mut()).zip(&s.paths) {
                        copy.feed(p.inst, p.own, c.d);
                        real.feed(p.inst, p.own);
                        if copy.current != real.state() {
                            bad.push(format!("d={} `{}` @{i}: {:?} {:?}", c.d, show(&c.ticks), copy.current, real.state()));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} ticks differ, e.g. {:?}", bad.len(), bad.first());
    }

    /// CI (task 0394): the same on every word of up to 6 ticks of `ok`, `degraded` and two bad
    /// states, own or not, for each debounce of the sweep. The letters of the sweep give no
    /// `degraded` tick, so only these words reach the recovery rule (`ok` and `degraded` count
    /// together).
    #[test]
    fn the_oracle_debounce_is_the_classifier_debounce_on_every_short_word() {
        let states = [PathState::Ok, PathState::Degraded, PathState::LanDown, PathState::WanDown];
        let ticks: Vec<(PathState, bool)> = states.iter().flat_map(|s| [(*s, false), (*s, true)]).collect();
        let n = ticks.len();
        for d in small().ds {
            for mut code in 0..n.pow(6) {
                let mut copy = Debounce { current: PathState::Unknown, candidate: None };
                let mut real = classify::Debounce::new(d);
                for i in 0..6 {
                    let (inst, own) = ticks[code % n];
                    code /= n;
                    copy.feed(inst, own, d);
                    real.feed(inst, own);
                    assert_eq!(copy.current, real.state(), "d={d} tick {i}: {inst:?} own {own}");
                }
            }
        }
    }
}
