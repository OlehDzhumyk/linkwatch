//! The sentence of a report without an outage in which the router of a path did not answer our
//! probes (task 0525): nothing failed, but "clean" would also claim the router layer.

use super::{Headline, with};
use crate::analyze::Report;
use crate::model::Verdict;

/// The measured paths of `report` with a silent gateway, each once (a pack merges sessions).
pub(super) fn paths(report: &Report) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for i in report.ifaces.iter().filter(|i| i.measured() && i.gateway.silent().is_some()) {
        if !out.contains(&i.iface) {
            out.push(i.iface.clone());
        }
    }
    out
}

/// The sentence for these paths; `None` without one.
pub(super) fn headline(verdict: Option<Verdict>, paths: &[String]) -> Option<Headline> {
    if paths.is_empty() {
        return None;
    }
    let list = paths.join(", ");
    let text =
        format!("No network outage was recorded, but the router layer is not measured on {list}: the router did not answer enough probes.");
    Some(with(verdict, "gateway_silent", "iface", list, text))
}
