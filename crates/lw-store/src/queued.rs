//! A record on its way to the writer, with the time its sender made it (task 0287).

use crate::model::Record;
use crate::receipt::Reply;
use chrono::{DateTime, SubsecRound, Utc};

/// A record and when its sender made it: wall time (milliseconds) and
/// `CLOCK_MONOTONIC`. The writer can write it seconds later, after a slow fsync (audit F5,
/// task 0287), and keeps these times.
pub(crate) struct Queued {
    pub rec: Record,
    pub ts: DateTime<Utc>,
    pub mono_ns: u64,
    /// CLOCK_BOOTTIME in ns at the same time, for the heartbeat file (task 0827); 0: not read.
    pub boot_ns: u64,
    /// The sender that waits for the answer of the writer ([`crate::StoreHandle::send_confirmed`]).
    pub reply: Option<Reply>,
}

impl Queued {
    /// Stamps `rec` now with the wall time of `clock`.
    pub(crate) fn now(rec: Record, clock: &dyn crate::Clock) -> Self {
        let ts = clock.now().trunc_subsecs(3);
        let (mono_ns, boot_ns) = clock.host_ns();
        Queued { rec, ts, mono_ns, boot_ns, reply: None }
    }
}

/// A wall time (milliseconds) and a `CLOCK_MONOTONIC` time in ns.
pub(crate) type Stamp = (DateTime<Utc>, u64);

/// The [`Stamp`] of now, with the wall time of `clock`.
pub(crate) fn stamp(clock: &dyn crate::Clock) -> Stamp {
    (clock.now().trunc_subsecs(3), clock.host_ns().0)
}
