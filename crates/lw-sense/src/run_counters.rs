//! The link and host counters that the run reads every few seconds (task 0422).
//!
//! One reader per source: `check` calls the same readers. Everything is a small file read below a
//! `root` (`/` in use, a fake tree in tests). A source that is not there is unknown, never 0.
//! The state table of the hard cases is in the task file `tasks/0422-collect-run-counters.md`.

use crate::model::RunCounters;
use std::path::PathBuf;

#[cfg(test)]
mod tests;

/// Reads the counters of the monitored interfaces and of the host, and keeps the read before.
pub struct Collector {
    root: PathBuf,
    ifaces: Vec<String>,
}

impl Collector {
    pub fn new(root: impl Into<PathBuf>, ifaces: Vec<String>) -> Self {
        Self { root: root.into(), ifaces }
    }

    /// The counters at the monotonic time `mono_ns`, with the changes since the call before.
    pub fn read(&mut self, mono_ns: u64) -> RunCounters {
        let _ = (&self.root, &self.ifaces, mono_ns);
        RunCounters::default()
    }
}
