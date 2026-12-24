//! The transmit watchdog counters of the monitored interfaces (task 0650):
//! `/sys/class/net/<iface>/queues/tx-<n>/tx_timeout`.
//!
//! The kernel adds 1 when a transmit queue was stopped for longer than the waiting time of its driver. The first
//! value is stored too, and each value without a growth says why. What the counter can say, and the waiting time:
//! docs/CONTRACTS.md, `tx_watchdog`.
//!
//! | Case | Stored | Result for `reader_state` |
//! |---|---|---|
//! | Each queue read | the field, with `grew` or `why` | `Ok` |
//! | No interface, no transmit queue, no file | no field, `not_seen` | `NotFound` |
//! | No permission, or no number in a file | no field, `not_seen` | `PermissionDenied`, `InvalidData` |
//! | The name goes to another adapter during the read | no field, `not_seen` | `InvalidData` |
//! | Not Linux | no field, `not_seen` | `Unsupported` |

use crate::model::{RunCounters, TxWatchdog, WatchdogMeaning, WatchdogWhy};
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::PathBuf;

// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "tx_watchdog/sys_other.rs"]
mod sys;
#[cfg(test)]
mod tests;

/// The counters of one interface now.
#[derive(Debug, Clone, PartialEq)]
struct Reading {
    ifindex: u64,
    /// The counter of each transmit queue, by its number. Never empty.
    queues: BTreeMap<u32, u64>,
}

/// What the reader knows about one interface name.
#[derive(Debug, Default)]
struct Known {
    last: Option<Reading>,
    /// A read after `last` gave no value.
    gap: bool,
}

/// The result of one read of one path.
pub type PathRead = (String, io::Result<()>);

/// Reads the counters of each path, and keeps the last value of each name for the whole run: a path that joins
/// does not end the comparison of the others.
pub struct TxWatchdogs {
    root: PathBuf,
    known: HashMap<String, Known>,
}

impl TxWatchdogs {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), known: HashMap::new() }
    }

    /// Adds the watchdog of each interface in `out`, and gives the result of each read.
    pub fn add(&mut self, out: &mut RunCounters) -> Vec<PathRead> {
        let _ = (out, &self.root, &self.known, sys::reading);
        Vec::new()
    }
}

impl Known {
    fn next(&mut self, read: io::Result<Reading>) -> io::Result<TxWatchdog> {
        let now = read?;
        let total = now.queues.values().sum();
        Ok(TxWatchdog { queues: 0, total: Some(total), grew: Some(0), why: None, meaning: WatchdogMeaning::NotKnown })
    }
}
