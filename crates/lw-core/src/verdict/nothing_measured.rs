//! A session in which no path (task 0383), or almost nothing (task 0390), was measured.
//!
//! A path is measured in a tick with link and an address (`IfaceReport::ticks`); a tick without
//! them is seen but not measured (`no_link_ticks`). The measured share of a path is its measured
//! ticks over its seen ticks, and the session has the share of its best path (task 0398): a path
//! that measured nothing (a cable not plugged) does not pull a good path down. With no measured
//! tick on any path the report has no data on the network at all, and when even the best path is
//! under `limits::MIN_MEASURED_SHARE` it has data on a small part of the session only: the
//! headline must not say that the paths are healthy. A live verdict that names a failure still
//! keeps its own sentence: a real outage is never hidden.
//!
//! The paths are those with a seen tick. Samples come from the monitored paths only (the
//! configured ones, else the detected ones: `run::resolve_ifaces`); an interface that only events
//! name has no seen tick and no share.

use super::{Headline, limits};
use crate::analyze::Report;
use crate::model::{LiveVerdict, Verdict};
use std::collections::BTreeMap;

/// How a report falls short of a measured session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unmeasured {
    /// No interface had link and an address in any tick.
    Nothing,
    /// Some ticks were measured, but each path under `limits::MIN_MEASURED_SHARE` of its seen ones.
    Little,
}

/// [`unmeasured`] over all interfaces of `report`. A report with an episode keeps the sentence of
/// what it found.
pub(super) fn of(report: &Report) -> Option<Unmeasured> {
    if !report.episodes.is_empty() {
        return None;
    }
    unmeasured(report.ifaces.iter().map(|i| (i.ticks, i.no_link_ticks)))
}

/// The rule on the `(measured, no link)` tick counts of each path; the report and `summary.json`
/// (the session list) both use it. `None` when the best path measured enough, or no path has a
/// seen tick.
pub fn unmeasured(paths: impl IntoIterator<Item = (u64, u64)>) -> Option<Unmeasured> {
    // A path without a seen tick has no share (0 / 0).
    let seen = paths.into_iter().filter(|&(measured, no_link)| measured + no_link > 0);
    let best = seen.map(|(measured, no_link)| measured as f64 / (measured + no_link) as f64).max_by(f64::total_cmp)?;
    if best <= 0.0 {
        return Some(Unmeasured::Nothing);
    }
    (best < limits::MIN_MEASURED_SHARE).then_some(Unmeasured::Little)
}

/// The headline for such a session, unless the live verdict names a failure.
/// With no episode (`of`) the report's own layer is only the default for the
/// number of paths (`SinglePath`, `AllOk`) and is ignored. Its verdict is `Unknown`: no layer can
/// be judged. With no link now the monitor says `Unknown` too, so the live view and the report
/// agree.
pub(super) fn headline(unmeasured: Option<Unmeasured>, live: Option<LiveVerdict>) -> Option<Headline> {
    let unmeasured = unmeasured.filter(|_| !live.is_some_and(LiveVerdict::failing))?;
    let (code, args, text) = match unmeasured {
        Unmeasured::Nothing => {
            let text = "No path was measured: no interface had link and an address during this session.";
            ("nothing_measured", BTreeMap::new(), text.to_string())
        }
        Unmeasured::Little => {
            let pct = (limits::MIN_MEASURED_SHARE * 100.0).to_string();
            let text = format!("Almost nothing was measured: the paths had link and an address for under {pct}% of this session.");
            ("little_measured", BTreeMap::from([("pct".to_string(), pct)]), text)
        }
    };
    Some(Headline { verdict: Some(Verdict::Unknown), code, args, text })
}
