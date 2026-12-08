//! The settings of the session store (`[storage]` in the config file) and their defaults.
//! A shared type: the config file fills it, the store writer reads it.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Storage {
    /// Below this many free bytes: stop writing samples, keep events.
    pub min_free_bytes: u64,
    /// Below this: write nothing but log to stderr/journal.
    pub critical_free_bytes: u64,
    /// fsync interval for open files.
    pub fsync_s: u64,
    /// Bounded channel size between producers and the writer.
    pub queue: usize,
    /// Compress files of previous days.
    pub compress_old: bool,
    /// `[storage.retention]` (ADR 0013): off by default, then nothing is deleted.
    pub retention: crate::Retention,
}

impl Default for Storage {
    fn default() -> Self {
        Self {
            min_free_bytes: 200 * 1024 * 1024,
            critical_free_bytes: 20 * 1024 * 1024,
            fsync_s: 5,
            queue: 4096,
            compress_old: true,
            retention: crate::Retention::default(),
        }
    }
}
