//! The live-only rule (task 0420): the headline that a live verdict gives with no report facts.
//!
//! The outage alert has a [`LiveVerdict`] only; the tick never builds a report (design 0417,
//! 3.2). [`headline`] is the sentence of the alert. [`super::explain_with`] calls [`own`] for its
//! live part, so a report with the same live verdict says the same words ([`super::Basis`]).

use super::{Counts, Headline, LiveVerdict, OnePath, host_stall, one_path, part_proven};
use crate::model::Verdict;
use std::collections::BTreeMap;

/// The message code of a live single path that fails with no layer named.
pub(super) const SINGLE_FAILING: &str = "single_failing";

/// The headline of `live` alone: what the alert says. `None` for `Unknown` (no verdict yet: no
/// alert, rule 1 of [`super`]).
pub fn headline(live: LiveVerdict) -> Option<Headline> {
    if live.verdict == Verdict::Unknown {
        return None;
    }
    let c = Counts { one_path: OnePath { live: Some(live), ..OnePath::default() }, ..Counts::default() };
    Some(super::explain_with(None, &c))
}

/// The sentence that the verdict `said` has of its own, before any sentence of its layer, in
/// this order: the stall sentence (task 0364), the one-path sentence of a layer (ADR 0010),
/// the sentence of a layer that a part of the paths proves (ADR 0027), and
/// [`SINGLE_FAILING`] for a live `SinglePath` when the report has no network incident to say
/// more about the path (with incidents, the health of the path is the better sentence).
pub(super) fn own(said: LiveVerdict, c: &Counts) -> Option<Headline> {
    host_stall::headline(said)
        .or_else(|| said.router_not_excluded().then(|| one_path::headline(said.verdict)).flatten())
        .or_else(|| said.part_proven.then(|| part_proven::headline(said.verdict)).flatten())
        .or_else(|| single_failing(said, c))
}

/// The sentence of a live single path that fails now, when the report has no network incident.
fn single_failing(said: LiveVerdict, c: &Counts) -> Option<Headline> {
    let live = c.one_path.live.filter(|l| *l == said && l.verdict == Verdict::SinglePath)?;
    (c.net == 0).then(|| Headline {
        verdict: Some(live.verdict),
        code: SINGLE_FAILING,
        args: BTreeMap::new(),
        text: "The one measured path is failing now; with one path the failing layer cannot be named. Add a second path to tell Wi-Fi from the line."
            .into(),
    })
}
