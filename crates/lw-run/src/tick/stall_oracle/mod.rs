//! Task 0371 (design step): the exhaustive check of the host-stall hold of urgent outage alerts
//! against the oracle of `docs/design/0371-stall-hold.md` (P1-P4 and the delay rule).
//!
//! It drives the real tick step over two paths and, over the same inputs, the reference step (the
//! step without the proof gate, `reference`) and the gate rules of the spec: the candidate rule and
//! the simpler rules that fail. Since task 0371 the real step is the candidate rule: the gate check
//! compares it with the reference step under the candidate gate. What it no longer guards: the
//! reference and the real step share the live hold (`OverrunHold`) and the live alert
//! (`OutageAlert`), so a change of the hold or the alert alone gives the same output in both (task
//! 0392). The recorded tables guard them: `stall_tests/table.rs`, `stall_tests.rs`,
//! `overrun_tests.rs` and the "Wanted" test of C1-C22 below. The deep sweeps are ignored (about
//! 1 min). Run them all (about 65 s in debug on the CI host):
//! `cargo test --locked -p lw-run --lib stall_oracle -- --include-ignored --nocapture`.

use super::*;

mod head;
mod input;
mod named;
mod oracle;
mod reference;
mod shadow;
mod sweep;

use head::{Sent, TickOut, WARM};
use input::{Letter, show};
use oracle::{PROPS, Prop};
use reference::{GateRule, HITS};
use std::sync::OnceLock;
use sweep::{CaseRun, Space, System, Tally, run_case, sweep};

const CANDIDATE: System = System::Rule(GateRule::Candidate);

/// The space of every CI run: each word of up to 2 letters, repeated.
fn small() -> Space {
    Space { ds: (1..=6).collect(), mins: vec![5], word_len: 2, once: false, tails: vec![Letter::Dead, Letter::Ok] }
}

/// The deep space: each word of up to 3 letters, repeated and alone, every tail, two minimums.
fn deep() -> Space {
    let tails = vec![Letter::Dead, Letter::WifiDead, Letter::EthDead, Letter::Ok];
    Space { ds: (1..=6).collect(), mins: vec![5, 10], word_len: 3, once: true, tails }
}

fn deep_tally() -> &'static Tally {
    static DEEP: OnceLock<Tally> = OnceLock::new();
    DEEP.get_or_init(|| {
        let rules: Vec<GateRule> = std::iter::once(GateRule::Candidate).chain(GateRule::SIMPLER).collect();
        sweep(&deep(), &rules)
    })
}

/// The events of the hold that some debounce does not reach.
fn unreached(t: &Tally) -> Vec<String> {
    let mut out = Vec::new();
    for (d, counts) in &t.hits {
        for (h, n) in HITS.iter().zip(counts) {
            if *n == 0 {
                out.push(format!("d={d} {h:?}"));
            }
        }
    }
    out
}

/// The violations of `sys` in the tally, as `P3 12` (cases).
fn broken(t: &Tally, sys: System, props: &[Prop]) -> Vec<String> {
    props.iter().filter(|p| t.count(sys, **p) > 0).map(|p| format!("{sys:?} {p:?} {}", t.count(sys, *p))).collect()
}

/// CI: on the small sweep, the real step is the reference with the candidate gate, the real step
/// and the candidate keep P1-P4, and every debounce reaches each event of the hold.
#[test]
fn the_small_sweep_meets_the_oracle() {
    let t = sweep(&small(), &[GateRule::Candidate]);
    let report = t.summary(&[System::Real, CANDIDATE]);
    println!("{report}");
    let mut bad = broken(&t, System::Real, &PROPS);
    bad.extend(broken(&t, CANDIDATE, &PROPS));
    bad.extend(t.gate.keys().map(|d| format!("gate differs for d={d}")));
    bad.extend(unreached(&t));
    assert!(bad.is_empty(), "{bad:?}\n{report}");
}

/// The first urgent alert of `outs`, as a tick index after the warm-up.
fn first_urgent(outs: &[TickOut]) -> Option<usize> {
    outs.iter().position(|o| o.alert == Sent::Urgent).map(|i| i - WARM)
}

fn violations(r: &CaseRun, sys: System) -> Vec<String> {
    r.found.iter().filter(|(s, _)| *s == sys).map(|(_, v)| format!("{:?}@{}", v.prop, v.at)).collect()
}

/// CI: the candidate keeps the oracle on every named input.
#[test]
fn the_candidate_meets_the_oracle_on_the_named_inputs() {
    for n in named::all() {
        let r = run_case(&n.case, &[GateRule::Candidate]);
        let found: Vec<_> = r.found.iter().filter(|(s, _)| *s == CANDIDATE).map(|(_, v)| v).collect();
        assert!(found.is_empty(), "{} `{}`: {found:?}", n.name, show(&n.case.ticks));
    }
}

/// CI: a real outage keeps its alert time: the base and the candidate send the urgent alert
/// of each row at the tick of the row.
#[test]
fn the_candidate_keeps_the_alert_time_of_the_rows() {
    for n in named::all() {
        let Some(want) = n.keep else { continue };
        let r = run_case(&n.case, &[GateRule::Candidate]);
        assert_eq!(first_urgent(&r.base), Some(want), "{}: base", n.name);
        assert_eq!(first_urgent(&r.outs[&CANDIDATE]), Some(want), "{}: candidate", n.name);
    }
}

/// CI (review 0394 r1 f1): the base sends no urgent alert on C22; the gate keeps that.
#[test]
fn the_base_sends_no_urgent_alert_on_c22() {
    let n = named::all().into_iter().find(|n| n.name == "C22-gemini-r2-f2a").expect("a named input");
    assert_eq!(first_urgent(&run_case(&n.case, &[]).base), None);
}

/// CI (task 0371): the real step gives the "Wanted" column of spec section 2 on each case
/// C1-C22: the tick of its first urgent alert, or none.
#[test]
fn the_real_step_sends_the_wanted_urgent_alert_of_each_case() {
    let got: Vec<String> = named::all()
        .iter()
        .filter_map(|n| {
            let real = first_urgent(&head::drive(&n.case.ticks, n.case.d, n.case.min).1);
            (real != n.want).then(|| format!("{}: got {real:?}, wanted {:?}", n.name, n.want))
        })
        .collect();
    assert!(got.is_empty(), "{got:#?}");
}

/// CI: each simpler rule of the spec breaks the oracle on its input; the candidate does not.
#[test]
fn each_simpler_rule_breaks_the_oracle_on_its_input() {
    let all = named::all();
    for (rule, name, prop) in named::SIMPLER_BREAKS {
        let n = all.iter().find(|n| n.name == name).expect("a named input");
        let r = run_case(&n.case, &[rule, GateRule::Candidate]);
        let sys = System::Rule(rule);
        assert!(r.found.iter().any(|(s, v)| *s == sys && v.prop == prop), "{rule:?} on {name}: {:?}", violations(&r, sys));
        assert!(violations(&r, CANDIDATE).is_empty(), "candidate on {name}: {:?}", violations(&r, CANDIDATE));
    }
}

/// The named inputs: the first urgent alert of the base, the real step and the candidate, and the
/// violations of the real step and the candidate.
fn named_report() -> (String, usize) {
    let mut s = String::from("named: name d min input | urgent base/real/candidate | real | candidate\n");
    let mut real_bad = 0;
    for n in named::all() {
        let r = run_case(&n.case, &[GateRule::Candidate]);
        let (real, cand) = (violations(&r, System::Real), violations(&r, CANDIDATE));
        real_bad += usize::from(!real.is_empty());
        let urgent = [first_urgent(&r.base), first_urgent(&r.outs[&System::Real]), first_urgent(&r.outs[&CANDIDATE])]
            .map(|u| u.map_or("-".to_string(), |u| u.to_string()));
        s += &format!(
            "  {} d={} min={} `{}` | {} | {} | {}\n",
            n.name,
            n.case.d,
            n.case.min,
            show(&n.case.ticks),
            urgent.join("/"),
            real.join(" "),
            cand.join(" ")
        );
    }
    (s, real_bad)
}

/// CI: the real step keeps the oracle on every named input (failed on base 352b468: P3 on C1 C2
/// C4-C8 C15).
#[test]
fn the_real_step_meets_the_oracle_on_the_named_inputs() {
    let (report, real_bad) = named_report();
    println!("{report}");
    assert_eq!(real_bad, 0, "{report}");
}

/// The real step keeps the oracle on the deep sweep (failed on base 352b468: P3 12726 cases).
#[test]
#[ignore = "0371 oracle: deep sweep, about 1 min"]
fn the_real_step_meets_the_oracle_on_the_deep_sweep() {
    let t = deep_tally();
    let report = t.summary(&[System::Real]);
    println!("{report}");
    assert!(broken(t, System::Real, &PROPS).is_empty(), "{report}");
}

/// The deep sweep: the candidate keeps P1-P4, each simpler rule breaks one, the real step is the
/// reference with the candidate gate, and every debounce reaches each event of the hold.
#[test]
#[ignore = "0371 oracle: deep sweep, about 1 min"]
fn the_deep_sweep_meets_the_oracle() {
    let t = deep_tally();
    let systems: Vec<System> = std::iter::once(CANDIDATE).chain(GateRule::SIMPLER.map(System::Rule)).collect();
    let report = t.summary(&systems);
    println!("{report}");
    let mut bad = broken(t, CANDIDATE, &PROPS);
    bad.extend(GateRule::SIMPLER.iter().filter(|r| broken(t, System::Rule(**r), &PROPS).is_empty()).map(|r| format!("{r:?} never fails")));
    bad.extend(t.gate.keys().map(|d| format!("gate differs for d={d}")));
    bad.extend(unreached(t));
    assert!(bad.is_empty(), "{bad:?}\n{report}");
}
