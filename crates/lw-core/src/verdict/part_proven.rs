//! The sentence of a layer that only some of the failing paths prove (ADR 0027).
//!
//! All paths failed beyond the first link, and only a part of them prove that the router answered
//! through the outage (`GatewayEvidence`). The layer comes from that part (`classify::part_proven`). The sentence does not say that all paths
//! reached the router, nor that the router was silent on the others: it can have answered there in
//! some ticks. The UI (`vc.*_part` in `locale_en.ts`) has the same English text; a test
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

/// The sentence of a layer beyond the router that a part of the paths proves. `None` for a verdict
/// that needs no such proof.
pub(super) fn headline(v: Verdict) -> Option<Headline> {
    let (code, saw) = match v {
        Verdict::LineProblem => ("line_part", "the ISP hop did not answer — issue is on the access line."),
        Verdict::InternetProblem => ("internet_part", "the ISP hop answered too, and external internet targets timed out."),
        Verdict::UpstreamProblem => (
            "upstream_part",
            "nothing beyond the router answered — the ISP hop was not seen, so the line and the internet cannot be told apart.",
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
    let text = format!("All paths failed, but only some of them prove that the router answered through the whole outage. On those, {saw}");
    Some(Headline { verdict: Some(v), code, args: BTreeMap::new(), text })
}
