//! A session in which no path (task 0383), or almost nothing (task 0390), was measured.
//!
//! A path is measured in a tick with link and an address (`IfaceReport::ticks`); a tick without
//! them (`no_link_ticks`) or without a result (`no_result_ticks`: nobody could read its state, task
//! 0628) is seen but not measured. The measured share of the session is the most measured ticks of
//! one path over the most seen ticks of one path (task 0398): a path that measured nothing (a
//! cable not plugged) does not pull a good path down. With no measured tick on
//! any path the report has no data on the network at all, and under `limits::MIN_MEASURED_SHARE`
//! it has data on a small part of the session only: the headline must not say that the paths are
//! healthy. A live verdict that names a failure still keeps its own sentence: a real outage is
//! never hidden.
//!
//! In one run every monitored path (the configured ones, else the detected ones:
//! `run::resolve_ifaces`) is seen in every tick, so the share is that of the best path. After a
//! restart a newly detected path is seen for a short time only: the longest seen time keeps its
//! own full share from speaking for the session. An interface that only events name has no seen
//! tick and changes neither side.

use super::{Headline, limits};
use crate::analyze::Report;
use crate::model::{LiveVerdict, Verdict};
use std::collections::BTreeMap;

/// How a report falls short of a measured session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unmeasured {
    /// No interface had link and an address in any tick.
    Nothing,
    /// Some ticks were measured, but under `limits::MIN_MEASURED_SHARE` of the longest seen time.
    Little,
    /// As `Nothing`, but a path had ticks without a result: nobody saw that it had no link.
    NothingRead,
    /// As `Little`, but a path had ticks without a result.
    LittleRead,
}

/// The seen ticks of one path, by what they gave (`classify::tick_class`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen {
    pub measured: u64,
    pub no_link: u64,
    pub no_result: u64,
}

/// [`unmeasured`] over all interfaces of `report`. A report with an episode keeps the sentence of
/// what it found.
pub(super) fn of(report: &Report) -> Option<Unmeasured> {
    if !report.episodes.is_empty() {
        return None;
    }
    unmeasured(report.ifaces.iter().map(|i| Seen { measured: i.ticks, no_link: i.no_link_ticks, no_result: i.no_result_ticks }))
}

/// The rule on the seen ticks of each path; the report and `summary.json` (the session list) both
/// use it. `None` when enough was measured, or no path has a seen tick.
pub fn unmeasured(paths: impl IntoIterator<Item = Seen>) -> Option<Unmeasured> {
    let (mut measured, mut seen, mut all_read) = (0, 0, true);
    for p in paths {
        measured = measured.max(p.measured);
        seen = seen.max(p.measured + p.no_link + p.no_result);
        all_read &= p.no_result == 0;
    }
    if seen == 0 || measured as f64 / seen as f64 >= limits::MIN_MEASURED_SHARE {
        return None;
    }
    Some(match (measured, all_read) {
        (0, true) => Unmeasured::Nothing,
        (0, false) => Unmeasured::NothingRead,
        (_, true) => Unmeasured::Little,
        (_, false) => Unmeasured::LittleRead,
    })
}

/// The headline for such a session, unless the live verdict names a failure.
/// With no episode (`of`) the report's own layer is only the default for the
/// number of paths (`SinglePath`, `AllOk`) and is ignored. Its verdict is `Unknown`: no layer can
/// be judged. With no link now the monitor says `Unknown` too, so the live view and the report
/// agree.
pub(super) fn headline(unmeasured: Option<Unmeasured>, live: Option<LiveVerdict>) -> Option<Headline> {
    let unmeasured = unmeasured.filter(|_| !live.is_some_and(LiveVerdict::failing))?;
    let pct = (limits::MIN_MEASURED_SHARE * 100.0).to_string();
    let (code, text) = match unmeasured {
        Unmeasured::Nothing => {
            ("nothing_measured", "No path was measured: no interface had link and an address during this session.".to_string())
        }
        Unmeasured::NothingRead => ("nothing_read", "No path was measured: the state of one or more paths could not be read.".to_string()),
        Unmeasured::Little => {
            ("little_measured", format!("Almost nothing was measured: the paths had link and an address for under {pct}% of this session."))
        }
        Unmeasured::LittleRead => (
            "little_read",
            format!("Almost nothing was measured: under {pct}% of this session. The state of one or more paths could not be read."),
        ),
    };
    let little = matches!(unmeasured, Unmeasured::Little | Unmeasured::LittleRead);
    let args = if little { BTreeMap::from([("pct".to_string(), pct)]) } else { BTreeMap::new() };
    Some(Headline { verdict: Some(Verdict::Unknown), code, args, text })
}
