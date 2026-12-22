//! Time spans of `compare`, and the clock tolerance between two sessions.

use chrono::{DateTime, Duration, Utc};

/// From, to.
pub(super) type Span = (DateTime<Utc>, DateTime<Utc>);

/// The clock tolerance of the comparison (`tolerance_s`).
pub(super) fn tolerance(seconds: f64) -> Duration {
    Duration::milliseconds((seconds * 1000.0).round() as i64)
}

/// How long `a` and `b` overlap.
pub(super) fn overlap(a: Span, b: Span) -> Duration {
    (a.1.min(b.1) - a.0.max(b.0)).max(Duration::zero())
}

/// `spans` in time order, with the ones that overlap or touch joined, so no time is in two of them.
pub(super) fn joined(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_unstable();
    let mut out: Vec<Span> = Vec::new();
    for (from, to) in spans {
        match out.last_mut() {
            Some(last) if from <= last.1 => last.1 = last.1.max(to),
            _ => out.push((from, to)),
        }
    }
    out
}
