//! A session in which no path was ever measured (task 0383).
//!
//! A path is measured in a tick with link and an address (`IfaceReport::ticks`). When every
//! configured path was seen only without them (`no_link_ticks`), the report has no data on the
//! network at all: the headline must not say that the paths are healthy. A live verdict that names
//! a failure still keeps its own sentence: a real outage is never hidden.

use super::Headline;
use crate::analyze::Report;
use crate::model::{LiveVerdict, Verdict};
use std::collections::BTreeMap;

/// Every interface of `report` was seen, but none had link and an address in any tick. A report
/// with an episode measured something, so it is never "nothing measured".
pub(super) fn of(report: &Report) -> bool {
    let ifaces = &report.ifaces;
    !ifaces.is_empty() && report.episodes.is_empty() && ifaces.iter().all(|i| i.ticks == 0) && ifaces.iter().any(|i| i.no_link_ticks > 0)
}

/// The headline for a session with no measured path, unless the live verdict names a failure.
/// With no episode (`of`) the report's own layer is only the default for the
/// number of paths (`SinglePath`, `AllOk`) and is ignored. Its verdict is `Unknown`: no layer can
/// be judged, and the monitor says `Unknown` too, so the live view and the report agree.
pub(super) fn headline(nothing_measured: bool, live: Option<LiveVerdict>) -> Option<Headline> {
    if !nothing_measured || live.is_some_and(LiveVerdict::failing) {
        return None;
    }
    Some(Headline {
        verdict: Some(Verdict::Unknown),
        code: "nothing_measured",
        args: BTreeMap::new(),
        text: "No path was measured: no interface had link and an address during this session.".into(),
    })
}
