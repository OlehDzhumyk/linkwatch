//! The sweep: every input of a bounded space, run through the real step, the frozen base step and
//! the gate rules; the oracle judges each run. One thread per debounce.

use super::base_step::{BaseTick, BaseTrack, GateRule, HITS};
use super::head::{Seen, TickOut, WARM, drive};
use super::input::{Letter, show};
use super::oracle::{PROPS, Prop, Reference, Violation, check};
use super::shadow::{OnTime, ShadowTrack};
use super::*;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

/// A system under the oracle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum System {
    Real,
    Rule(GateRule),
}

/// One input with its debounce and `min_outage_s`.
#[derive(Clone, Debug)]
pub(super) struct Case {
    pub(super) d: u32,
    pub(super) min: u64,
    pub(super) ticks: Vec<Letter>,
}

/// One case: its violations by system, the first tick where the real step and the frozen base step
/// with the candidate gate differ (task 0371: the real step is that rule), the events of the hold it reached, and the outputs (for the reports).
pub(super) struct CaseRun {
    pub(super) found: Vec<(System, Violation)>,
    pub(super) copy_diff: Option<usize>,
    pub(super) hits: [bool; 5],
    pub(super) outs: BTreeMap<System, Vec<TickOut>>,
    pub(super) base: Vec<TickOut>,
}

fn replay(seen: &[Seen], facts: &[OnTime], c: &Case, rule: GateRule) -> (Vec<BaseTick>, [bool; 5]) {
    let mut track = BaseTrack::new(c.d, c.min, rule);
    let ticks = seen.iter().zip(facts).enumerate().map(|(i, (s, f))| track.step(s, i, f)).collect();
    (ticks, track.hits())
}

/// Runs `c` through the real step, the reference and each of `rules`.
pub(super) fn run_case(c: &Case, rules: &[GateRule]) -> CaseRun {
    let (seen, real) = drive(&c.ticks, c.d, c.min);
    let mut shadow = ShadowTrack::new(c.d, c.min);
    let facts: Vec<OnTime> = seen.iter().enumerate().map(|(i, s)| shadow.step(s, i)).collect();
    let (base, hits) = replay(&seen, &facts, c, GateRule::Base);
    let r = Reference { base, facts, late: seen.iter().map(|s| s.late).collect(), d: c.d };
    let base: Vec<TickOut> = r.base.iter().map(|b| b.out).collect();
    let candidate: Vec<TickOut> = replay(&seen, &r.facts, c, GateRule::Candidate).0.iter().map(|b| b.out).collect();
    let copy_diff = real.iter().zip(&candidate).position(|(a, b)| a != b).map(|i| i.saturating_sub(WARM));
    let mut found: Vec<(System, Violation)> = check(&r, &real).into_iter().map(|v| (System::Real, v)).collect();
    let mut outs = BTreeMap::new();
    for rule in rules {
        let out: Vec<TickOut> = replay(&seen, &r.facts, c, *rule).0.iter().map(|b| b.out).collect();
        found.extend(check(&r, &out).into_iter().map(|v| (System::Rule(*rule), v)));
        outs.insert(System::Rule(*rule), out);
    }
    outs.insert(System::Real, real);
    CaseRun { found, copy_diff, hits, outs, base }
}

/// A bounded space: per debounce and `min_outage_s`, a prefix (none, or `D`, `W`, `H` for `d` or
/// `cap` ticks), a body (each word of the sweep letters up to `word_len`, repeated to `cap + 2`
/// ticks, and with `once` also alone) and a tail (one of `tails`, long enough for the mark to
/// clear and the alert to come). `cap` is the weak cap of the base hold.
pub(super) struct Space {
    pub(super) ds: Vec<u32>,
    pub(super) mins: Vec<u64>,
    pub(super) word_len: usize,
    pub(super) once: bool,
    pub(super) tails: Vec<Letter>,
}

fn words(max_len: usize) -> Vec<Vec<Letter>> {
    let mut all: Vec<Vec<Letter>> = vec![vec![]];
    let mut last: Vec<Vec<Letter>> = vec![vec![]];
    for _ in 0..max_len {
        last = last
            .iter()
            .flat_map(|w| {
                Letter::SWEEP.iter().map(move |l| {
                    let mut longer = w.clone();
                    longer.push(*l);
                    longer
                })
            })
            .collect();
        all.extend(last.iter().cloned());
    }
    all.retain(|w| !w.is_empty());
    all
}

impl Space {
    pub(super) fn cases(&self, d: u32, min: u64) -> Vec<Case> {
        let settle = 2 * (d as usize - 1);
        let cap = classify::limits::MAX_HELD_OVERRUN_TICKS as usize + settle;
        let clear = (classify::limits::STALL_CLEAR_ON_TIME_TICKS as usize).max(settle + 1);
        let tail = cap + clear + min as usize + 2 * d as usize;
        let mut prefixes = vec![vec![]];
        for p in [Letter::Dead, Letter::WifiDead, Letter::EthDead] {
            prefixes.extend([d as usize, cap].map(|n| vec![p; n]));
        }
        let mut bodies: Vec<Vec<Letter>> = Vec::new();
        for w in words(self.word_len) {
            bodies.push(w.iter().copied().cycle().take(cap + 2).collect());
            if self.once && w.len() < cap + 2 {
                bodies.push(w);
            }
        }
        let mut out = Vec::new();
        for p in &prefixes {
            for b in &bodies {
                for z in &self.tails {
                    let mut ticks = p.clone();
                    ticks.extend(b.iter().copied().chain(std::iter::repeat_n(*z, tail)));
                    out.push(Case { d, min, ticks });
                }
            }
        }
        out
    }
}

/// A violation (or a copy difference) with its input, for the report.
#[derive(Clone, Debug)]
pub(super) struct Example {
    pub(super) case: Case,
    pub(super) at: usize,
    pub(super) what: String,
}

impl Example {
    fn line(&self) -> String {
        format!("d={} min={} `{}` @{}: {}", self.case.d, self.case.min, show(&self.case.ticks), self.at, self.what)
    }

    /// The shorter input first, then the earlier tick.
    fn better(&self, other: &Example) -> bool {
        (self.case.ticks.len(), self.at) < (other.case.ticks.len(), other.at)
    }
}

/// The counts of a sweep.
#[derive(Default)]
pub(super) struct Tally {
    pub(super) cases: usize,
    pub(super) ticks: usize,
    /// Per debounce: the cases that reach each event of the hold ([`HITS`] order).
    pub(super) hits: BTreeMap<u32, [usize; 5]>,
    /// Per system and property: the cases with a violation and the best example.
    pub(super) found: BTreeMap<(System, Prop), (usize, Example)>,
    /// Per debounce: the cases where the real step differs from the frozen base step with the
    /// candidate gate.
    pub(super) copy: BTreeMap<u32, (usize, Example)>,
}

/// Adds `n` cases with the example `ex` to a count, and keeps the better example.
fn keep<K: Ord>(slot: Entry<'_, K, (usize, Example)>, ex: Example, n: usize) {
    match slot {
        Entry::Occupied(mut e) => {
            let (count, best) = e.get_mut();
            *count += n;
            if ex.better(best) {
                *best = ex;
            }
        }
        Entry::Vacant(e) => {
            e.insert((n, ex));
        }
    }
}

impl Tally {
    fn add(&mut self, c: &Case, r: CaseRun) {
        self.cases += 1;
        self.ticks += c.ticks.len();
        let hits = self.hits.entry(c.d).or_default();
        hits.iter_mut().zip(r.hits).for_each(|(n, h)| *n += usize::from(h));
        let mut once = BTreeSet::new();
        for (sys, v) in r.found {
            if once.insert((sys, v.prop)) {
                keep(self.found.entry((sys, v.prop)), Example { case: c.clone(), at: v.at, what: v.what }, 1);
            }
        }
        if let Some(at) = r.copy_diff {
            keep(
                self.copy.entry(c.d),
                Example { case: c.clone(), at, what: "real step differs from the frozen base step with the candidate gate".into() },
                1,
            );
        }
    }

    fn merge(&mut self, o: Tally) {
        self.cases += o.cases;
        self.ticks += o.ticks;
        self.hits.extend(o.hits);
        for (key, (n, ex)) in o.found {
            keep(self.found.entry(key), ex, n);
        }
        for (key, (n, ex)) in o.copy {
            keep(self.copy.entry(key), ex, n);
        }
    }

    /// The cases of `sys` that break `prop`.
    pub(super) fn count(&self, sys: System, prop: Prop) -> usize {
        self.found.get(&(sys, prop)).map_or(0, |(n, _)| *n)
    }

    /// The report of the sweep for the systems `systems`.
    pub(super) fn summary(&self, systems: &[System]) -> String {
        let mut s = format!("sweep: {} cases, {} ticks\n", self.cases, self.ticks);
        for (d, hits) in &self.hits {
            let line: Vec<String> = HITS.iter().zip(hits).map(|(h, n)| format!("{h:?} {n}")).collect();
            s += &format!("  reach d={d}: {}\n", line.join(", "));
        }
        if self.copy.is_empty() {
            s += "  copy: the real step equals the frozen base step with the candidate gate on every tick\n";
        }
        for (d, (n, ex)) in &self.copy {
            s += &format!("  copy d={d}: {n} cases differ, e.g. {}\n", ex.line());
        }
        for sys in systems {
            let counts: Vec<String> = PROPS.iter().map(|p| format!("{p:?} {}", self.count(*sys, *p))).collect();
            s += &format!("  {sys:?}: {}\n", counts.join(", "));
            for p in PROPS {
                if let Some((_, ex)) = self.found.get(&(*sys, p)) {
                    s += &format!("    {p:?} e.g. {}\n", ex.line());
                }
            }
        }
        s
    }
}

/// The sweep of `space` with the gate `rules`, one thread per debounce.
pub(super) fn sweep(space: &Space, rules: &[GateRule]) -> Tally {
    let parts: Vec<Tally> = std::thread::scope(|scope| {
        let handles: Vec<_> = space
            .ds
            .iter()
            .map(|d| {
                scope.spawn(move || {
                    let mut t = Tally::default();
                    for min in &space.mins {
                        for c in space.cases(*d, *min) {
                            let r = run_case(&c, rules);
                            t.add(&c, r);
                        }
                    }
                    t
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("a sweep thread")).collect()
    });
    let mut all = Tally::default();
    parts.into_iter().for_each(|p| all.merge(p));
    all
}
