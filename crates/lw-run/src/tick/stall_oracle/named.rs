//! The named inputs of the check (spec "Cases"): task 0371 "Why" and "Round 3 open findings", the
//! hard cases of the design brief, the rows whose alert time must stay, and one input per simpler
//! rule. The default is d=3, `min_outage_s` 10.

use super::base_step::GateRule;
use super::input::word;
use super::oracle::Prop;
use super::sweep::Case;

/// A named input.
pub(super) struct Named {
    pub(super) name: &'static str,
    pub(super) case: Case,
    /// The tick of the base urgent alert of a row; the candidate must keep it.
    pub(super) keep: Option<usize>,
}

fn named(name: &'static str, d: u32, min: u64, parts: &[(&str, usize)], keep: Option<usize>) -> Named {
    Named { name, case: Case { d, min, ticks: word(parts) }, keep }
}

/// Every named input.
pub(super) fn all() -> Vec<Named> {
    let mut v = findings();
    v.extend(hard_cases());
    v.extend(rows());
    v
}

/// Task 0371 "Why" and "Round 3 open findings".
fn findings() -> Vec<Named> {
    vec![
        named("why1-layer", 3, 10, &[("D", 5), ("O", 1), ("SWW", 8)], None),
        named("why2-weak-ok-idle", 3, 10, &[("D", 3), ("S", 5), ("D", 1), ("S", 3), ("O", 1), ("D", 1)], None),
        named("r3a-pin-after-stall", 3, 10, &[("D", 9), ("S", 5), ("DSDS", 1), ("D", 20)], None),
        named("r3b-67pct", 3, 10, &[("D", 3), ("SSSSSOSSSDDD", 5)], None),
        named("r3b-67pct-min60", 3, 60, &[("D", 3), ("SSSSSOSSSDDD", 5)], None),
        named("r3c-eo-after-k", 3, 10, &[("H", 7), ("S", 3), ("HHX", 1)], None),
        named("r3d-d5", 5, 10, &[("D", 5), ("S", 5), ("D", 1), ("S", 5), ("O", 3), ("D", 1), ("OOOOD", 5)], None),
        named("r3d-eo-d3", 3, 10, &[("H", 3), ("S", 3), ("HXH", 1), ("S", 3), ("D", 20)], None),
        named("r3d-d9-min60", 9, 60, &[("D", 9), ("OOOOOOOOD", 12)], None),
    ]
}

/// The hard cases of the design brief that the findings do not cover, and the inputs of the
/// simpler rules.
fn hard_cases() -> Vec<Named> {
    vec![
        named("two-layers-after-stall", 3, 10, &[("D", 3), ("S", 1), ("WH", 12)], None),
        named("late-ok-in-outage", 3, 10, &[("D", 3), ("LDD", 10)], None),
        named("late-ok-after-stall", 3, 10, &[("D", 5), ("S", 3), ("L", 3), ("W", 20)], None),
        named("long-stall-heavy-start", 3, 10, &[("D", 3), ("SSSSSD", 6), ("D", 30)], None),
        named("stall-before-min", 3, 10, &[("D", 8), ("S", 5), ("D", 20)], None),
        named("flap-after-stall", 3, 10, &[("S", 5), ("WH", 15)], None),
    ]
}

/// Rows of the 0343 table (`stall_tests/table.rs`) and of round 3 (R49, R50, R54): the base
/// urgent alert tick. R10 and R11 are I2b and I2 of task 0364.
fn rows() -> Vec<Named> {
    vec![
        named("R6", 3, 10, &[("D", 6), ("SUUUU", 6)], Some(12)),
        named("R10", 3, 10, &[("D", 5), ("S", 1), ("D", 4), ("S", 1), ("D", 20)], Some(12)),
        named("R11", 3, 10, &[("D", 5), ("SDDDD", 10)], Some(12)),
        named("R12", 3, 10, &[("S", 6), ("DDDDS", 10)], Some(21)),
        named("R13", 3, 10, &[("D", 5), ("S", 8), ("D", 20)], Some(27)),
        named("R19", 3, 10, &[("W", 5), ("SSSWWWWWW", 10)], Some(12)),
        named("R31", 3, 10, &[("D", 5), ("SDODO", 10)], Some(16)),
        named("R49", 3, 10, &[("D", 3), ("WH", 20)], Some(12)),
        named("R50", 3, 10, &[("D", 3), ("S", 1), ("DW", 12)], Some(12)),
        named("R54", 3, 10, &[("W", 5), ("SSSWWWW", 10)], Some(15)),
    ]
}

/// Each simpler rule of the spec, the named input that breaks it, and the property it breaks.
pub(super) const SIMPLER_BREAKS: [(GateRule, &str, Prop); 8] = [
    (GateRule::Base, "why1-layer", Prop::P3),
    (GateRule::Base, "why2-weak-ok-idle", Prop::P3),
    (GateRule::OfTickLayer, "why1-layer", Prop::P3),
    (GateRule::InstantLayer, "two-layers-after-stall", Prop::P4),
    (GateRule::NoMajority, "why2-weak-ok-idle", Prop::P3),
    (GateRule::RunOnly, "long-stall-heavy-start", Prop::P4),
    (GateRule::RecentOnly, "stall-before-min", Prop::P4),
    (GateRule::KeepWeak, "why1-layer", Prop::P3),
];
