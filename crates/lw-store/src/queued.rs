//! A record on its way to the writer, with the time its sender made it (task 0287).

use crate::clock::mono_ns;
use crate::model::Record;
use chrono::{DateTime, SubsecRound, Utc};

/// A record and when its sender made it: wall time (milliseconds, as `Writer::now`) and
/// `CLOCK_MONOTONIC`. The writer can write it seconds later, after a slow fsync (audit F5,
/// task 0287), and keeps these times.
pub(crate) struct Queued {
    pub rec: Record,
    pub ts: DateTime<Utc>,
    pub mono_ns: u64,
}

impl Queued {
    /// Stamps `rec` now with the wall time of `clock`.
    pub(crate) fn now(rec: Record, clock: &dyn crate::Clock) -> Self {
        let (ts, mono_ns) = stamp(clock);
        Queued { rec, ts, mono_ns }
    }
}

/// The wall time of `clock` (milliseconds) and `CLOCK_MONOTONIC`, now.
pub(crate) fn stamp(clock: &dyn crate::Clock) -> (DateTime<Utc>, u64) {
    (clock.now().trunc_subsecs(3), mono_ns())
}
