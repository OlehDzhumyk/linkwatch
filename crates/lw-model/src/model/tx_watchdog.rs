//! The transmit watchdog of the kernel for one interface (task 0650).
//!
//! The kernel counts one for each time that it found a transmit queue stopped for longer than the waiting time
//! of the driver. It counts only while the interface has a carrier and its driver has a watchdog. The waiting
//! time, its source in the kernel and the limits of the count: docs/CONTRACTS.md, `tx_watchdog`.

use super::*;

/// The counters `queues/tx-<n>/tx_timeout` of one interface at one read. The field is absent in a line when no
/// counter was read: the event `reader_state` of `tx_watchdog` says if the source is missing or did not read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct TxWatchdog {
    /// Count of the transmit queues that the interface has now. Each one was read.
    pub queues: u32,
    /// Sum of the counters of these queues since the interface exists, not a change. Absent: removed for a guest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    /// Watchdog counts since the last line that has `tx_watchdog` for the interface; `secs` of the line can be
    /// another time. Exact for the queues that sysfs shows at both reads: a queue that came and went between
    /// them is not in it. Absent: not known, and `why` has the cause. Never negative. 0 with the meaning
    /// `not_known` is no good news.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grew: Option<u64>,
    /// Why `grew` is absent, covers a longer time (`after_gap`) or is only a lower limit (`queues_changed`).
    /// Absent: `grew` is the growth since the read before, exact for the queues that sysfs shows at both reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<WatchdogWhy>,
    pub meaning: WatchdogMeaning,
}

/// Why the growth of a watchdog counter is not known, not complete, or not of one interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WatchdogWhy {
    /// The first value of this interface name since the reader started.
    FirstRead,
    /// Another interface has the name now (a new interface index). Its counters started at 0: no repair.
    NewAdapter,
    /// The same interface index, and a counter is lower than before: the count started again. No repair.
    CounterRestart,
    /// The same interface and the same queues, but one or more reads before this one gave no value. `grew` covers
    /// the whole gap, from the last read with a value to this one: not only the time since the line before.
    AfterGap,
    /// Queues came or went. `grew` has only the queues of both reads, so it is a lower limit; it is absent
    /// when that is 0, and when a read before this one gave no value. A difference of `total` says nothing here.
    QueuesChanged,
    /// A cause of a newer version.
    #[serde(other)]
    Other,
}

/// What a value of the counter can say. No file of the kernel says if a driver has a watchdog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WatchdogMeaning {
    /// The counter is above 0 on this interface, so its driver has a watchdog.
    Counts,
    /// The counter is 0. A driver without a watchdog gives the same 0, so it does not say that the adapter works.
    NotKnown,
    /// A meaning of a newer version.
    #[serde(other)]
    Other,
}
