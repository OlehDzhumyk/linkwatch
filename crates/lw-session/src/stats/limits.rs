//! Numbers of the statistics view (docs/design/canary-mark-and-stats.md §2), each with its reason.

/// A change against the previous period is shown only when both periods have at least this share
/// of measured time: with less, a few hours decide the number ("not enough data").
pub const STATS_MIN_COVERAGE: f64 = 0.5;

/// A day that ended waits this long (minutes after its end) for its summary before it counts as not
/// measured (task 0599). Reason: the daily task builds it 10 to 11 minutes after midnight, or as
/// long after a start (`lw-run`, `daily_task`), as a job of the heavy queue, which can run another
/// job first. A build that failed must not hide for longer.
pub const STATS_SUMMARY_WAIT_MIN: i64 = 30;

/// The most outage rows of one answer, newest first; the rest are counted. Reason: a bad month
/// can hold thousands of short outages, and the page and the JSON must stay small.
pub const STATS_OUTAGES_MAX: usize = 200;

/// The worst hours shown, as in a daily summary (ADR 0013 D6 rule 3).
pub(super) const STATS_WORST_HOURS: usize = 3;

/// Seconds of one UTC day: the measured time of a day is at most this.
pub(super) const DAY_S: f64 = 86_400.0;
