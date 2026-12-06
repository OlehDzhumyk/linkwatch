//! The sentence of a layer that one path named alone (task 0300, ADR 0010).
//!
//! One path names a layer beyond the router only with the gateway evidence of its episode
//! (`classify::one_path_verdict`). It still cannot exclude the router itself, so every such
//! sentence ends with [`ROUTER_NOT_EXCLUDED`]. The UI (`vc.single_*` in `locale_en.ts`) has the
//! same English text; a test in the support report keeps them equal.

use super::Headline;
use crate::analyze::Report;
use crate::model::Verdict;
use std::collections::BTreeMap;

/// The last sentence of every one-path layer headline, and of the live alert of one path.
pub const ROUTER_NOT_EXCLUDED: &str = "With one path, the router itself is not excluded.";

/// Which layers of a report come from one path alone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnePath {
    /// The layers that a one-path episode named (`Episode::one_path`).
    pub layers: Vec<Verdict>,
    /// One path of the report was measured (`ticks > 0`; a path measures only with link), or
    /// none was and at most one is configured: a live verdict comes from one path.
    pub single: bool,
}

impl OnePath {
    /// The one-path facts of a report.
    pub(super) fn of(report: &Report) -> Self {
        let mut layers: Vec<Verdict> = report
            .episodes
            .iter()
            .filter(|e| e.one_path && e.is_network_caused() && e.cause.provable_by_one_path())
            .map(|e| e.cause)
            .collect();
        layers.sort_by_key(|v| v.as_str());
        layers.dedup();
        let measured = report.ifaces.iter().filter(|i| i.ticks > 0).count();
        // Nothing measured yet: the configured paths are all there is to go by.
        let single = if measured == 0 { report.ifaces.len() <= 1 } else { measured == 1 };
        OnePath { layers, single }
    }

    /// The layer `v` comes from one path: a one-path episode named it, or it is the live verdict
    /// (`live`) of a report with one measured path.
    pub(super) fn says(&self, v: Verdict, live: bool) -> bool {
        v.provable_by_one_path() && (self.layers.contains(&v) || (live && self.single))
    }
}

/// The sentence of a layer that one path named: what the path saw, then [`ROUTER_NOT_EXCLUDED`].
/// `None` for a verdict that one path cannot prove.
pub(super) fn headline(v: Verdict) -> Option<Headline> {
    let (code, saw) = match v {
        Verdict::LineProblem => ("single_line", "The one path reached the router but failed at the provider's first hop: likely the line."),
        Verdict::InternetProblem => {
            ("single_internet", "On the one path the router and the provider answered, but internet targets timed out.")
        }
        Verdict::UpstreamProblem => (
            "single_upstream",
            "The one path reached the router but failed beyond it. The provider's first hop was not seen, so the line and the internet cannot be told apart.",
        ),
        Verdict::Dns => ("single_dns", "On the one path IP probes worked, but name resolution (DNS) failed."),
        _ => return None,
    };
    Some(Headline { verdict: Some(v), code, args: BTreeMap::new(), text: format!("{saw} {ROUTER_NOT_EXCLUDED}") })
}
