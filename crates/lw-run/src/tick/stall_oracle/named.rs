//! The named inputs of the check (spec "Cases"): task 0371 "Why" and "Round 3 open findings", the
//! hard cases of the design brief, the rows whose alert time must stay, the must inputs of the
//! reviews, and one input per simpler rule. The default is d=3, `min_outage_s` 10.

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
    /// The first urgent alert of the real step: the "Wanted" column of spec section 2 (`None`: no
    /// urgent alert).
    pub(super) want: Option<usize>,
}

fn named(name: &'static str, d: u32, min: u64, parts: &[(&str, usize)], want: Option<usize>) -> Named {
    Named { name, case: Case { d, min, ticks: word(parts) }, keep: None, want }
}

/// A row (case C16): d=3, `min_outage_s` 10, the base alert tick stays.
fn row(name: &'static str, parts: &[(&str, usize)], tick: usize) -> Named {
    Named { keep: Some(tick), ..named(name, 3, 10, parts, Some(tick)) }
}

/// Every named input.
pub(super) fn all() -> Vec<Named> {
    let mut v = findings();
    v.extend(hard_cases());
    v.extend(rows());
    v.extend(reviews());
    v
}

/// Task 0371 "Why" and "Round 3 open findings".
fn findings() -> Vec<Named> {
    vec![
        named("C1-why1-layer", 3, 10, &[("D", 5), ("O", 1), ("SWW", 8)], None),
        named("C2-why2-weak-ok-idle", 3, 10, &[("D", 3), ("S", 5), ("D", 1), ("S", 3), ("O", 1), ("D", 1)], None),
        named("C3-r3a-pin-after-stall", 3, 10, &[("D", 9), ("S", 5), ("DSDS", 1), ("D", 20)], Some(14)),
        named("C4-r3b-67pct", 3, 10, &[("D", 3), ("SSSSSOSSSDDD", 5)], None),
        named("C5-r3b-67pct-min60", 3, 60, &[("D", 3), ("SSSSSOSSSDDD", 5)], None),
        named("C6-r3c-eo-after-k", 3, 10, &[("H", 7), ("S", 3), ("HHX", 1)], None),
        named("C7-r3d-d5", 5, 10, &[("D", 5), ("S", 5), ("D", 1), ("S", 5), ("O", 3), ("D", 1), ("OOOOD", 5)], Some(24)),
        named("C8-r3d-eo-d3", 3, 10, &[("H", 3), ("S", 3), ("HXH", 1), ("S", 3), ("D", 20)], Some(14)),
        named("C9-r3d-d9-min60", 9, 60, &[("D", 9), ("OOOOOOOOD", 12)], Some(71)),
    ]
}

/// The hard cases of the design brief that the findings do not cover, and the inputs of the
/// simpler rules.
fn hard_cases() -> Vec<Named> {
    vec![
        named("C10-two-layers-after-stall", 3, 10, &[("D", 3), ("S", 1), ("WH", 12)], Some(12)),
        named("C11-late-ok-in-outage", 3, 10, &[("D", 3), ("LDD", 10)], None),
        named("C12-late-ok-after-stall", 3, 10, &[("D", 5), ("S", 3), ("L", 3), ("W", 20)], Some(23)),
        named("C13-long-stall-heavy-start", 3, 10, &[("D", 3), ("SSSSSD", 6), ("D", 30)], Some(52)),
        named("C14-stall-before-min", 3, 10, &[("D", 8), ("S", 5), ("D", 20)], Some(13)),
        named("C15-flap-after-stall", 3, 10, &[("S", 5), ("WH", 15)], None),
    ]
}

/// Rows of the 0343 table (`stall_tests/table.rs`) and of round 3 (R49, R50, R54): the base
/// urgent alert tick. R10 and R11 are I2b and I2 of task 0364.
fn rows() -> Vec<Named> {
    vec![
        row("C16-R6", &[("D", 6), ("SUUUU", 6)], 12),
        row("C16-R10", &[("D", 5), ("S", 1), ("D", 4), ("S", 1), ("D", 20)], 12),
        row("C16-R11", &[("D", 5), ("SDDDD", 10)], 12),
        row("C16-R12", &[("S", 6), ("DDDDS", 10)], 21),
        row("C16-R13", &[("D", 5), ("S", 8), ("D", 20)], 27),
        row("C16-R19", &[("W", 5), ("SSSWWWWWW", 10)], 12),
        row("C16-R31", &[("D", 5), ("SDODO", 10)], 16),
        row("C16-R49", &[("D", 3), ("WH", 20)], 12),
        row("C16-R50", &[("D", 3), ("S", 1), ("DW", 12)], 12),
        row("C16-R54", &[("W", 5), ("SSSWWWW", 10)], 15),
    ]
}

/// The must inputs of the 0371 reviews (task 0394): gemini and opus rounds 1 and 2.
fn reviews() -> Vec<Named> {
    vec![
        named("C17-gemini-r1-f1", 3, 10, &[("D", 3), ("S", 5), ("D", 1), ("S", 3), ("O", 1), ("S", 2), ("D", 2), ("O", 1), ("D", 1)], None),
        named("C18-gemini-r2-f1", 3, 10, &[("D", 3), ("S", 5), ("D", 1), ("S", 2), ("O", 1), ("S", 2), ("D", 2), ("O", 1), ("D", 1)], None),
        named("C19-opus-r2-f1", 3, 10, &[("D", 3), ("S", 5), ("O", 1), ("S", 1), ("D", 1), ("S", 1), ("D", 2)], None),
        named("C20-gemini-r1-f2a", 3, 10, &[("D", 5), ("S", 1), ("O", 1), ("DDO", 15)], Some(13)),
        named("C21-gemini-r1-f2b", 3, 10, &[("D", 5), ("S", 1), ("O", 1), ("DODON", 10)], Some(12)),
        // Base sends no urgent alert on this input; the old head sent u@13 (gemini r2 f2); the gate
        // keeps base.
        named("C22-gemini-r2-f2a", 3, 10, &[("D", 3), ("S", 1), ("DODOD", 1), ("SDSOD", 5)], None),
    ]
}

/// Each simpler rule of the spec, the named input that breaks it, and the property it breaks.
pub(super) const SIMPLER_BREAKS: [(GateRule, &str, Prop); 8] = [
    (GateRule::Base, "C1-why1-layer", Prop::P3),
    (GateRule::Base, "C2-why2-weak-ok-idle", Prop::P3),
    (GateRule::OfTickLayer, "C1-why1-layer", Prop::P3),
    (GateRule::InstantLayer, "C10-two-layers-after-stall", Prop::P4),
    (GateRule::NoMajority, "C2-why2-weak-ok-idle", Prop::P3),
    (GateRule::RunOnly, "C13-long-stall-heavy-start", Prop::P4),
    (GateRule::RecentOnly, "C14-stall-before-min", Prop::P4),
    (GateRule::KeepWeak, "C1-why1-layer", Prop::P3),
];
