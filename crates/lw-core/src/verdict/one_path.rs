//! The sentence of a layer that one path named alone (task 0300, ADR 0010).
//!
//! One path names a layer beyond the router only with the gateway evidence of its episode
//! (`classify::one_path_verdict`). It still cannot exclude the router itself, so every such
//! sentence ends with [`ROUTER_NOT_EXCLUDED`]. The UI (`vc.single_*` in `locale_en.ts`) has the
//! same English text; a test in the support report keeps them equal.

use super::Headline;
use crate::analyze::Report;
pub use crate::model::LiveVerdict;
use crate::model::Verdict;
use std::collections::BTreeMap;

/// The last sentence of every one-path layer headline, and of the live alert of one path.
pub const ROUTER_NOT_EXCLUDED: &str = "With one path, the router itself is not excluded.";

/// Which layers of a report come from one path alone, or from a part of the failing paths.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnePath {
    /// The layers that a one-path episode named (`Episode::one_path`).
    pub layers: Vec<Verdict>,
    /// The layers that only some of the failing paths prove (`Episode::part_proven`) in more than
    /// half of the episodes that name them: the headline describes most of the outages.
    pub part_layers: Vec<Verdict>,
    /// The live verdict and whether exactly one path takes part in it, as the monitor wrote
    /// them in the same tick (`classify::one_path`). `None` without a live verdict: then no
    /// sentence says "right now".
    pub live: Option<LiveVerdict>,
}

impl OnePath {
    /// The one-path facts of a report.
    pub(super) fn of(report: &Report) -> Self {
        let mut layers: Vec<Verdict> = report.episodes.iter().filter(|e| e.is_one_path_layer()).map(|e| e.cause).collect();
        layers.sort_by_key(|v| v.as_str());
        layers.dedup();
        OnePath { layers, part_layers: super::part_proven::layers(report), live: None }
    }

    /// The layer that the sentence describes, and whether one path alone, or only a part of the
    /// failing paths, names it. A live
    /// verdict wins over `recorded`, the layer of the report: the monitor says both
    /// ([`OnePath::live`]); the paths of now decide, not an earlier episode. Without it, the
    /// layer is `recorded`, from one path when a one-path episode named it.
    pub(super) fn says(&self, recorded: Option<Verdict>) -> Option<LiveVerdict> {
        self.live.or_else(|| {
            recorded.map(|verdict| LiveVerdict {
                part_proven: self.part_layers.contains(&verdict),
                ..LiveVerdict::new(verdict, self.layers.contains(&verdict))
            })
        })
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
            "The one path reached the router but failed beyond it. The provider's first hop was not seen in most of the outage, so the line and the internet cannot be told apart.",
        ),
        Verdict::Dns => ("single_dns", "On the one path IP probes worked, but name resolution (DNS) failed."),
        Verdict::AllOk
        | Verdict::WifiProblem
        | Verdict::WiredProblem
        | Verdict::RouterProblem
        | Verdict::RouterOrBeyond
        | Verdict::Mixed
        | Verdict::SinglePath
        | Verdict::Unknown => return None,
    };
    Some(Headline { verdict: Some(v), code, args: BTreeMap::new(), text: format!("{saw} {ROUTER_NOT_EXCLUDED}") })
}
