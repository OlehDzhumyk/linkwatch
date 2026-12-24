//! The transmit watchdog counters of the monitored interfaces (task 0650):
//! `/sys/class/net/<iface>/queues/tx-<n>/tx_timeout`.
//!
//! The kernel adds 1 when a transmit queue was stopped for longer than the waiting time of its driver. The first
//! value is stored too, and a growth that is not known, not complete or not of one interval says why. What the
//! counter can say, and the waiting time: docs/CONTRACTS.md, `tx_watchdog`.
//!
//! | Case | Stored | Result for `reader_state` |
//! |---|---|---|
//! | Each queue read | the field, with `grew` or `why` | `Ok` |
//! | No interface, no transmit queue, no file | no field, `not_seen` | `NotFound` |
//! | No permission, or no number in a file | no field, `not_seen` | `PermissionDenied`, `InvalidData` |
//! | The name goes to another adapter during the read | no field, `not_seen` | `InvalidData` |
//! | Not Linux | no field, `not_seen` | `Unsupported` |

use crate::link::valid_name;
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

/// The name of the source in `RunCounters::not_seen`.
const SOURCE: &str = "tx_watchdog";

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
        let mut results = Vec::with_capacity(out.links.len());
        for link in &mut out.links {
            let iface = &link.iface;
            // The other counters of this line did not see the interface: the line stays one statement.
            let there = !out.not_seen.contains(iface);
            let read = if there && valid_name(iface) {
                sys::reading(&self.root.join("sys/class/net").join(iface))
            } else {
                Err(io::ErrorKind::NotFound.into())
            };
            let result = self.known.entry(iface.clone()).or_default().next(read).map(|w| link.tx_watchdog = Some(w));
            if there && result.is_err() {
                out.not_seen.push(format!("{iface}:{SOURCE}"));
            }
            results.push((iface.clone(), result));
        }
        results
    }
}

impl Known {
    /// Takes one read, and compares it with the last one that gave a value.
    fn next(&mut self, read: io::Result<Reading>) -> io::Result<TxWatchdog> {
        let now = read.inspect_err(|_| self.gap = true)?;
        let (grew, why) = match &self.last {
            None => (None, Some(WatchdogWhy::FirstRead)),
            Some(before) => growth(before, &now, self.gap),
        };
        let total = now.queues.values().fold(0, |sum: u64, n| sum.saturating_add(*n));
        let queues = u32::try_from(now.queues.len()).unwrap_or(u32::MAX);
        // Only the watchdog of the kernel adds to the counter, so a value above 0 proves that the driver has one.
        let meaning = if total > 0 { WatchdogMeaning::Counts } else { WatchdogMeaning::NotKnown };
        (self.last, self.gap) = (Some(now), false);
        Ok(TxWatchdog { queues, total: Some(total), grew, why, meaning })
    }
}

/// The growth from `before` to `now`, and why it is not known, not complete or not of one interval. The strongest
/// cause wins: a new adapter makes each other comparison false. `gap`: a read between the two gave no value.
fn growth(before: &Reading, now: &Reading, gap: bool) -> (Option<u64>, Option<WatchdogWhy>) {
    if before.ifindex != now.ifindex {
        return (None, Some(WatchdogWhy::NewAdapter));
    }
    // The queues of both reads. Each queue is compared alone: a sum hides a restart, and a queue that comes back
    // brings its old count.
    let both: Option<Vec<u64>> = now.queues.iter().filter_map(|(n, v)| before.queues.get(n).map(|old| v.checked_sub(*old))).collect();
    let Some(both) = both else { return (None, Some(WatchdogWhy::CounterRestart)) };
    let grew = both.iter().fold(0, |sum: u64, n| sum.saturating_add(*n));
    match (before.queues.keys().eq(now.queues.keys()), gap) {
        (true, false) => (Some(grew), None),
        (true, true) => (Some(grew), Some(WatchdogWhy::AfterGap)), // the growth of the whole gap
        (false, false) => (Some(grew).filter(|n| *n > 0), Some(WatchdogWhy::QueuesChanged)),
        // Two causes, and `why` has room for one: it cannot say "a part of the queues, over a longer time".
        (false, true) => (None, Some(WatchdogWhy::QueuesChanged)),
    }
}
