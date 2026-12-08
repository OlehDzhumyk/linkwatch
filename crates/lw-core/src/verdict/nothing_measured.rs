//! A session in which no path (task 0383), or almost nothing (task 0390), was measured.
//!
//! A path is measured in a tick with link and an address (`IfaceReport::ticks`); a tick without
//! them is seen but not measured (`no_link_ticks`). Both are summed over all interfaces of the
//! report, also a path that never had carrier and takes no part in the verdict. With no measured
//! tick the report has no data on the network at all, and under `limits::MIN_MEASURED_SHARE` of
//! the seen ticks it has data on a small part of the session only: the headline must not say that
//! the paths are healthy. A live verdict that names a failure still keeps its own sentence: a real
//! outage is never hidden.

use super::{Headline, limits};
use crate::analyze::Report;
use crate::model::{LiveVerdict, Verdict};
use std::collections::BTreeMap;

/// How a report falls short of a measured session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unmeasured {
    /// No interface had link and an address in any tick.
    Nothing,
    /// Some ticks were measured, but under `limits::MIN_MEASURED_SHARE` of the seen ones.
    Little,
}

/// [`unmeasured`] over all interfaces of `report`. A report with an episode keeps the sentence of
/// what it found.
pub(super) fn of(report: &Report) -> Option<Unmeasured> {
    if !report.episodes.is_empty() {
        return None;
    }
    unmeasured(report.ifaces.iter().map(|i| i.ticks).sum(), report.ifaces.iter().map(|i| i.no_link_ticks).sum())
}

/// The rule on the tick counts of all paths together; the report and `summary.json` (the session
/// list) both use it. `None` when enough was measured, or no tick was seen without link.
pub fn unmeasured(measured: u64, no_link: u64) -> Option<Unmeasured> {
    if no_link == 0 {
        return None;
    }
    if measured == 0 {
        return Some(Unmeasured::Nothing);
    }
    // `no_link > 0`, so the divisor is not 0.
    let share = measured as f64 / (measured + no_link) as f64;
    (share < limits::MIN_MEASURED_SHARE).then_some(Unmeasured::Little)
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
