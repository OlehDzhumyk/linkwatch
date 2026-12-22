//! The one rule for "this point was up" in `compare` (task 0613). The kinds, the tallies, the list
//! `unaffected` (`cluster::correlate`) and the corrected causes (`one_path::reconcile`) use it.
//!
//! A point is proof of a working network only for the time in which it measured and no path of it
//! failed. The cause of its own outage does not matter: an outage that is unclear, or that the host
//! or our own load explains, does not show the network up.
//!
//! - Up for nearly all of the time ([`stayed_up`]): the point is a witness. It is `unaffected`, and
//!   it can make a failure local or band-specific and correct a cause.
//! - Up for a real part of it ([`partly_up`]): no such witness, but the router and the line worked
//!   in that part, so the outage is not `shared_outage` (review 0613 r1 f1).
//! - Else the point takes no part, as a polluted point (rule M15).
//!
//! Limits: one failed path is enough, also when the cable of the same point stayed up. A hole in the
//! recording that is no session gap, and a tick with no result, count as up.

use super::SessionRow;
use super::span::{Span, joined, overlap};
use crate::analyze::SessionResult;
use crate::limits::{PARTLY_UP_MIN_SHARE, STAYED_UP_MIN_SHARE};
use chrono::Duration;

/// Whether `s` stayed up during `span`: no gap touches it, and `s` is proven up for at least
/// [`STAYED_UP_MIN_SHARE`] of it.
pub(super) fn stayed_up(s: &SessionResult, span: Span, tol: Duration) -> bool {
    !s.gaps.iter().any(|&gap| touches(gap, span, tol)) && proven_share(s, span, tol) >= STAYED_UP_MIN_SHARE
}

/// Whether `s` is proven up for a real part of `span`: more than [`PARTLY_UP_MIN_SHARE`] of it.
pub(super) fn partly_up(s: &SessionResult, span: Span, tol: Duration) -> bool {
    proven_share(s, span, tol) > PARTLY_UP_MIN_SHARE
}

/// Whether `other` overlaps `span` when the clocks differ by up to `tol`.
fn touches(other: Span, span: Span, tol: Duration) -> bool {
    other.0 < span.1 + tol && other.1 > span.0 - tol
}

/// The share of `span` (0 to 1) that is inside the session and surely outside its outages and gaps.
///
/// A clock difference moves an outage and does not make it longer. So an outage takes at most its own
/// length, and at most what it covers of the span when it moves by `tol` to either side. Outages of
/// two paths at the same time count once.
fn proven_share(s: &SessionResult, span: Span, tol: Duration) -> f64 {
    let (Some(from), Some(to)) = (s.report.from, s.report.to) else { return 0.0 };
    let measured = (span.0.max(from), span.1.min(to));
    if !SessionRow::measures(&s.report) || measured.0 >= measured.1 {
        return 0.0;
    }
    let outages = s.report.episodes.iter().map(|ep| (ep.start, ep.end));
    let not_up = joined(outages.chain(s.gaps.iter().copied()).filter(|&o| touches(o, measured, tol)).collect());
    let lost: Duration = not_up.into_iter().map(|(f, t)| (t - f).min(overlap((f - tol, t + tol), measured))).sum();
    let proven = (measured.1 - measured.0 - lost).max(Duration::zero());
    proven.num_milliseconds() as f64 / (span.1 - span.0).num_milliseconds() as f64
}
