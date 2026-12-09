//! A support pack in which every session is a polluted measuring point (task 0414, rule M15).
//!
//! A polluted point neither confirms nor denies a fault, so the pack counts none of its sessions
//! (`pack_rules::every_point_polluted`). "Waiting for enough samples" would be false: more time on
//! the same hosts does not help. The sentence names no layer and blames no network.
//!
//! The near case (task 0453): the polluted points measured, and the clean points have no data. "No
//! path was measured" would be false for the pack, so `only_polluted_measured` says what is true.

use super::Headline;
use crate::model::Verdict;
use std::collections::BTreeMap;

/// The headline when every point is polluted. Its verdict is `Unknown`: no layer can be judged.
pub(super) fn headline(every_point_polluted: bool) -> Option<Headline> {
    every_point_polluted.then(|| Headline {
        verdict: Some(Verdict::Unknown),
        code: "all_points_polluted",
        args: BTreeMap::new(),
        text: "Every measuring point was busy or faulty, so no point can confirm a network fault.".into(),
    })
}

/// The headline when polluted points measured and the counted (clean) points measured nothing
/// (`pack_rules::only_polluted_measured`). Its verdict is `Unknown`: no layer can be judged.
pub(super) fn only_polluted_measured(only_polluted_measured: bool) -> Option<Headline> {
    only_polluted_measured.then(|| Headline {
        verdict: Some(Verdict::Unknown),
        code: "only_polluted_measured",
        args: BTreeMap::new(),
        text: "Only busy or faulty points measured; the other points measured nothing.".into(),
    })
}
