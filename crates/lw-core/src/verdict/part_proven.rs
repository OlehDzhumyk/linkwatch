//! The sentence of a layer that not every failing path proves alone (ADR 0027).
//!
//! All paths failed beyond the first link. Only a part of them prove that the router answered through
//! the outage (`GatewayEvidence`), or only the paths together do (task 0816); the layer comes from
//! those (`classify::part_proven`). The sentence is true for both. It does not say that all paths
//! reached the router, that one path had the answers of another one, nor that the router was silent
//! on a path: it can have answered there in some ticks. `upstream_part` makes no claim about the time
//! in which the ISP hop or the internet answered: the hop can have answered in most of the outage, and in a part of it
//! only DNS can have failed (task 0819). The UI (`vc.*_part` in `locale_en.ts`) has the same English text; a test
//! in the support report keeps them equal.

use super::Headline;
use crate::analyze::{Episode, Report};
use crate::model::Verdict;
use std::collections::BTreeMap;

/// The layers that more than half of their network-caused episodes prove on a part of the paths.
pub(super) fn layers(report: &Report) -> Vec<Verdict> {
    let count = |v: Verdict, pick: fn(&Episode) -> bool| {
        report.episodes.iter().filter(|e| e.cause == v && e.is_network_caused() && pick(e)).count()
    };
    Verdict::ALL.into_iter().filter(|v| v.is_beyond_router() && count(*v, |e| e.part_proven) * 2 > count(*v, |_| true)).collect()
}

/// The sentence of a layer beyond the router that not every path proves alone. `None` for a verdict
/// that needs no such proof.
pub(super) fn headline(v: Verdict) -> Option<Headline> {
    let (code, saw) = match v {
        Verdict::LineProblem => {
            ("line_part", "The ISP hop did not answer on the paths that give this result — issue is on the access line.")
        }
        Verdict::InternetProblem => {
            ("internet_part", "The ISP hop answered on one path at least, and external internet targets timed out.")
        }
        Verdict::UpstreamProblem => (
            "upstream_part",
            "The paths that give this result failed beyond the router, and the answers of the ISP hop do not show whether the line or the internet failed.",
        ),
        Verdict::AllOk
        | Verdict::WifiProblem
        | Verdict::WiredProblem
        | Verdict::RouterProblem
        | Verdict::RouterOrBeyond
        | Verdict::Dns
        | Verdict::Mixed
        | Verdict::SinglePath
        | Verdict::Unknown => return None,
    };
    let text = format!("All paths failed, but not every path proves alone that the router answered through the whole outage. {saw}");
    Some(Headline { verdict: Some(v), code, args: BTreeMap::new(), text })
}
