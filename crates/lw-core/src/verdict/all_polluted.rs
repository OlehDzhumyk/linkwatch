//! A support pack in which every session is a polluted measuring point (task 0414, rule M15).
//!
//! A polluted point neither confirms nor denies a fault, so the pack counts none of its sessions
//! (`pack_rules::every_point_polluted`). "Waiting for enough samples" would be false: more time on
//! the same hosts does not help. The sentence names no layer and blames no network.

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
