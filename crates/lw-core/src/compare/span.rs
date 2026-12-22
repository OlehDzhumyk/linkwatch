//! Time spans of `compare`, and the clock tolerance between two sessions.

use chrono::{DateTime, Duration, Utc};

/// From, to.
pub(super) type Span = (DateTime<Utc>, DateTime<Utc>);

/// The clock tolerance of the comparison (`tolerance_s`).
pub(super) fn tolerance(seconds: f64) -> Duration {
    Duration::milliseconds((seconds * 1000.0).round() as i64)
}

/// The parts of `span` outside every span of `cuts`, each cut widened by `tol` on both sides.
pub(super) fn outside(span: Span, cuts: impl IntoIterator<Item = Span>, tol: Duration) -> Vec<Span> {
    cuts.into_iter().fold(vec![span], |parts, (from, to)| {
        let split = |(f, t): Span| [(f, t.min(from - tol)), (f.max(to + tol), t)];
        parts.into_iter().flat_map(split).filter(|(f, t)| f < t).collect()
    })
}
