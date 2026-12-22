//! The one rule for "this point was up" in `compare` (task 0613). The kinds, the tallies, the list
//! `unaffected` (`cluster::correlate`) and the corrected causes (`one_path::reconcile`) use it.
//!
//! A point is proof of a working network only for the time in which it measured and did not fail.
//! The cause of its own outage does not matter: an outage that is unclear, or that the host or our
//! own load explains, does not show the network up.
//!
//! - No path failed for nearly all of the time ([`stayed_up`]): the point is a witness. It is
//!   `unaffected`, and it can make a failure local or band-specific and correct a cause.
//! - At least one path was up for a real part of it ([`partly_up`]): no such witness, but the router
//!   and the line worked in that part, so the outage is not `shared_outage` (review 0613 r1 f1).
//! - Else the point takes no part, as a polluted point (rule M15).
//!
//! Limits: one failed path is enough to be no witness, also when the other path of the point was up.
//! The end of a session has no clock tolerance. A hole in the recording that is no session gap, and a
//! tick with no result, count as up.

use super::SessionRow;
use super::span::{Span, joined, overlap};
use crate::analyze::{Episode, IfaceReport, SessionResult};
use crate::limits::{PARTLY_UP_MIN_SHARE, PARTLY_UP_MIN_SHARE_OF_SHORT, PARTLY_UP_MIN_TOLERANCES, STAYED_UP_MIN_SHARE};
use crate::model::Verdict;
use chrono::Duration;

/// Whether `s` stayed up during `span`: no gap touches it, and all paths of `s` together are proven
/// up for at least [`STAYED_UP_MIN_SHARE`] of it.
pub(super) fn stayed_up(s: &SessionResult, span: Span, tol: Duration) -> bool {
    let outages: Vec<Span> = s.report.episodes.iter().map(time_of).collect();
    SessionRow::measures(&s.report)
        && !s.gaps.iter().any(|&gap| touches(gap, span, tol))
        && share(up_time(s, &outages, span, tol), span) >= STAYED_UP_MIN_SHARE
}

/// The measured paths of `s` that were each up for a real part of `span` (review 0613 r2 f1). Both
/// must hold for the path:
/// - it is proven up for more than [`PARTLY_UP_MIN_SHARE`] of the span;
/// - without the tolerance, it was up for longer than [`PARTLY_UP_MIN_TOLERANCES`] tolerances, or for
///   [`PARTLY_UP_MIN_SHARE_OF_SHORT`] of the span. The span of two failed points contains the
///   difference of their clocks, and no path was up in that time (review 0613 r2 f2).
pub(super) fn partly_up(s: &SessionResult, span: Span, tol: Duration) -> Vec<&IfaceReport> {
    let up = |path: &&IfaceReport| {
        let not_up: Vec<Span> = s.report.episodes.iter().filter(|ep| !was_up_beside(s, path, ep)).map(time_of).collect();
        let seen = up_time(s, &not_up, span, Duration::zero());
        let real = seen > tol * PARTLY_UP_MIN_TOLERANCES || share(seen, span) >= PARTLY_UP_MIN_SHARE_OF_SHORT;
        real && share(up_time(s, &not_up, span, tol), span) > PARTLY_UP_MIN_SHARE
    };
    s.report.ifaces.iter().filter(|path| path.measured()).filter(up).collect()
}

/// Whether `ep` is an outage of another path that does not hide `path`. `analyze` compared the paths
/// of the session in that time: `path` measured then when it has an outage of its own beside `ep`
/// (that one counts by itself), or when the layer verdict of `ep` says that another path was fine.
/// With any other verdict `path` had no link then, so it proves nothing.
fn was_up_beside(s: &SessionResult, path: &IfaceReport, ep: &Episode) -> bool {
    let own_beside = || s.report.episodes.iter().any(|own| own.iface == path.iface && touches(time_of(own), time_of(ep), Duration::zero()));
    let another_was_fine = matches!(ep.cause, Verdict::WifiProblem | Verdict::WiredProblem | Verdict::Mixed);
    ep.iface != path.iface && (another_was_fine || own_beside())
}

fn time_of(ep: &Episode) -> Span {
    (ep.start, ep.end)
}

/// Whether `other` overlaps `span` when the clocks differ by up to `tol`.
fn touches(other: Span, span: Span, tol: Duration) -> bool {
    other.0 < span.1 + tol && other.1 > span.0 - tol
}

/// The time of `span` that is inside the session and surely outside `outages` and the session gaps.
///
/// A clock difference moves an outage and does not make it longer. So an outage takes at most its own
/// length, and at most what it covers of the span when it moves by `tol` to either side. Outages of
/// two paths at the same time count once.
fn up_time(s: &SessionResult, outages: &[Span], span: Span, tol: Duration) -> Duration {
    let (Some(from), Some(to)) = (s.report.from, s.report.to) else { return Duration::zero() };
    let measured = (span.0.max(from), span.1.min(to));
    if measured.0 >= measured.1 {
        return Duration::zero();
    }
    let not_up = joined(outages.iter().chain(&s.gaps).copied().filter(|&o| touches(o, measured, tol)).collect());
    let lost: Duration = not_up.into_iter().map(|(f, t)| (t - f).min(overlap((f - tol, t + tol), measured))).sum();
    (measured.1 - measured.0 - lost).max(Duration::zero())
}

/// The share of `span` (0 to 1) that `time` is; 0 for an empty span.
fn share(time: Duration, span: Span) -> f64 {
    let all = (span.1 - span.0).num_milliseconds();
    if all > 0 { time.num_milliseconds() as f64 / all as f64 } else { 0.0 }
}
