//! The one rule for "this point stayed up" in `compare` (task 0613). The kinds, the tallies, the
//! list `unaffected` (`cluster::correlate`) and the corrected causes (`one_path::reconcile`) use it.
//!
//! A point is proof of a working network only for the time in which it measured and no path of it
//! failed. The cause of its own outage does not matter: an outage that is unclear, or that the host
//! or our own load explains, does not show the network up. A point with too little proven time takes
//! no part in the incident, as a polluted point (rule M15): it confirms nothing and denies nothing.
//!
//! Limit: one failed path is enough, also when the cable of the same point stayed up. A point with a
//! network fault on its Wi-Fi is no witness through its cable either.

use super::SessionRow;
use super::span::{Span, outside};
use crate::analyze::SessionResult;
use crate::limits::STAYED_UP_MIN_SHARE;
use chrono::Duration;

/// Whether `s` stayed up during `span`: it measured, has no gap at that time, and at least
/// [`STAYED_UP_MIN_SHARE`] of the span is inside the session and outside each of its outages. An
/// outage is widened by the clock tolerance `tol`, because the clocks of two points can differ by it.
pub(super) fn stayed_up(s: &SessionResult, span: Span, tol: Duration) -> bool {
    let (start, end) = span;
    let (Some(from), Some(to)) = (s.report.from, s.report.to) else { return false };
    let gapped = s.gaps.iter().any(|&(gap_from, gap_to)| gap_from < end + tol && gap_to > start - tol);
    if !SessionRow::measures(&s.report) || gapped {
        return false;
    }
    let measured = (start.max(from), end.min(to));
    if measured.0 >= measured.1 {
        return false;
    }
    let outages = s.report.episodes.iter().map(|ep| (ep.start, ep.end));
    let up: Duration = outside(measured, outages, tol).into_iter().map(|(f, t)| t - f).sum();
    up.num_milliseconds() as f64 >= STAYED_UP_MIN_SHARE * (end - start).num_milliseconds() as f64
}
