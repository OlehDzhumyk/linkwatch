//! The one rule for "this point was up" (tasks 0613, 0622). In `compare` the kinds, the tallies, the
//! list `unaffected` (`cluster::correlate`) and the corrected causes (`one_path::reconcile`) use it.
//! The support pack uses it for "the cable stayed up" (`pack_rules::wifi_only`).
//!
//! A path is proof of a working network only for the time in which it was measured and did not fail.
//! The cause of its own outage does not matter: an outage that is unclear, or that the host or our
//! own load explains, does not show the network up. The analyzer gives the times of each path without
//! a link, a probe result or a sample (`IfaceReport::not_measured`).
//!
//! - One path was up for nearly all of the time ([`path_stayed_up`]): the router and everything
//!   beyond it worked for that path, so it corrects a cause that one other path named alone.
//! - No path failed or was without a measurement for nearly all of the time ([`stayed_up`]): the
//!   point is a witness. It is `unaffected`, and it can make a failure local or band-specific.
//! - At least one path was up for a real part of it ([`partly_up`]): no such witness, but the router
//!   and the line worked in that part, so the outage is not `shared_outage` (review 0613 r1 f1).
//! - Else the point takes no part, as a polluted point (rule M15).
//!
//! Each of these needs at least one tick of the point in the time that was up ([`has_a_tick`]): with slow
//! ticks a short outage of another point can be between two of them (review 0622 r1 f3).
//!
//! Limits: one path that failed or lost its link is enough to be no witness, also when the other path
//! of the point was up. A path that was never measured does not count. The end of a session has no
//! clock tolerance.

use super::SessionRow;
use super::span::{Span, joined, overlap};
use crate::analyze::{Episode, IfaceReport, SessionResult};
use crate::limits::{PARTLY_UP_MIN_SHARE, PARTLY_UP_MIN_SHARE_OF_SHORT, PARTLY_UP_MIN_TOLERANCES, STAYED_UP_MIN_SHARE};
use chrono::Duration;

/// Whether `s` stayed up during `span`: no gap touches it, and all measured paths of `s` together are
/// proven up for at least [`STAYED_UP_MIN_SHARE`] of it.
pub(super) fn stayed_up(s: &SessionResult, span: Span, tol: Duration) -> bool {
    let not_measured = s.report.ifaces.iter().filter(|path| path.measured()).flat_map(|path| &path.not_measured);
    let not_up = s.report.episodes.iter().map(time_of).chain(not_measured.copied());
    SessionRow::measures(&s.report)
        && !s.gaps.iter().any(|&gap| touches(gap, span, tol))
        && nearly_all(s, up_time(s, not_up, span, tol), span)
}

/// Whether `path` of `s` is itself proven up for at least [`STAYED_UP_MIN_SHARE`] of `span`, whatever
/// the other paths of `s` did. `tol`: how far the clock of `s` can be from the clock of `span`.
pub(crate) fn path_stayed_up(s: &SessionResult, path: &IfaceReport, span: Span, tol: Duration) -> bool {
    path.measured() && nearly_all(s, path_up_time(s, path, span, tol), span)
}

/// Whether the network-caused outage of `path` is in one incident with `span`: they overlap, or the
/// clock tolerance joins them, as in `cluster::clusters`. Then the path is no witness against the cause
/// of that incident, however short its own outage was (review 0622 r1 f2).
pub(super) fn failed_with(s: &SessionResult, path: &IfaceReport, span: Span, tol: Duration) -> bool {
    let joins = |ep: &Episode| ep.start <= span.1 + tol && span.0 <= ep.end + tol;
    s.report.episodes.iter().any(|ep| ep.iface == path.iface && ep.is_network_caused() && joins(ep))
}

/// Whether the time `up` of `s` is a proof for `span`: nearly all of it, with a tick.
fn nearly_all(s: &SessionResult, up: Duration, span: Span) -> bool {
    has_a_tick(s, up) && share(up, span) >= STAYED_UP_MIN_SHARE
}

/// Whether a time of the length `up` surely has a tick of `s`: it is at least one tick long. The ticks
/// keep a grid, so this holds wherever the grid and the clock of `s` are, and a time that starts after a
/// hole starts with a tick. The report has no times of the good ticks, only their distance.
fn has_a_tick(s: &SessionResult, up: Duration) -> bool {
    up >= Duration::milliseconds((s.report.tick_s * 1000.0) as i64)
}

/// The measured paths of `s` that were each up for a real part of `span` (review 0613 r2 f1). All of
/// this must hold for the path:
/// - it is proven up for more than [`PARTLY_UP_MIN_SHARE`] of the span;
/// - without the tolerance, it was up for longer than [`PARTLY_UP_MIN_TOLERANCES`] tolerances, or for
///   [`PARTLY_UP_MIN_SHARE_OF_SHORT`] of the span. The span of two failed points contains the
///   difference of their clocks, and no path was up in that time (review 0613 r2 f2);
/// - that time has a tick ([`has_a_tick`]).
pub(super) fn partly_up(s: &SessionResult, span: Span, tol: Duration) -> Vec<&IfaceReport> {
    let up = |path: &&IfaceReport| {
        let seen = path_up_time(s, path, span, Duration::zero());
        let real = seen > tol * PARTLY_UP_MIN_TOLERANCES || share(seen, span) >= PARTLY_UP_MIN_SHARE_OF_SHORT;
        real && has_a_tick(s, seen) && share(path_up_time(s, path, span, tol), span) > PARTLY_UP_MIN_SHARE
    };
    s.report.ifaces.iter().filter(|path| path.measured()).filter(up).collect()
}

/// The time of `span` in which `path` was surely up ([`up_time`]): only its own outages and its own
/// times without a measurement count, so the other paths of `s` hide nothing.
fn path_up_time(s: &SessionResult, path: &IfaceReport, span: Span, tol: Duration) -> Duration {
    let own = s.report.episodes.iter().filter(|ep| ep.iface == path.iface).map(time_of);
    up_time(s, own.chain(path.not_measured.iter().copied()), span, tol)
}

fn time_of(ep: &Episode) -> Span {
    (ep.start, ep.end)
}

/// Whether `other` overlaps `span` when the clocks differ by up to `tol`.
fn touches(other: Span, span: Span, tol: Duration) -> bool {
    other.0 < span.1 + tol && other.1 > span.0 - tol
}

/// The time of `span` that is inside the session and surely outside the times `not_up` and the session
/// gaps.
///
/// A clock difference moves such a time and does not make it longer. So it takes at most its own
/// length, and at most what it covers of the span when it moves by `tol` to either side. Times that
/// overlap count once.
fn up_time(s: &SessionResult, not_up: impl Iterator<Item = Span>, span: Span, tol: Duration) -> Duration {
    let (Some(from), Some(to)) = (s.report.from, s.report.to) else { return Duration::zero() };
    let measured = (span.0.max(from), span.1.min(to));
    if measured.0 >= measured.1 {
        return Duration::zero();
    }
    let not_up = joined(not_up.chain(s.gaps.iter().copied()).filter(|&o| touches(o, measured, tol)).collect());
    let lost: Duration = not_up.into_iter().map(|(f, t)| (t - f).min(overlap((f - tol, t + tol), measured))).sum();
    (measured.1 - measured.0 - lost).max(Duration::zero())
}

/// The share of `span` (0 to 1) that `time` is; 0 for an empty span.
fn share(time: Duration, span: Span) -> f64 {
    let all = (span.1 - span.0).num_milliseconds();
    if all > 0 { time.num_milliseconds() as f64 / all as f64 } else { 0.0 }
}
