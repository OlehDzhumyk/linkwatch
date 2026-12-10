//! The bounds of the journal reader, each with its reason.

use std::time::Duration;

/// The longest time of one poll; facts go out at its end. A hit must reach the store within a
/// few seconds: the store stamps the `driver_reset` alert when it gets it, and the analyzer counts
/// a reset without a cause only up to 5 s after the outage began (`DRIVER_RESET_MAX_OFFSET_S`). A
/// 10 s poll would miss it.
pub(super) const WAIT: Duration = Duration::from_secs(1);

/// The longest wait of one library step for a change of the journal files (also the stat interval
/// when inotify is not available). A poll is at most `WAIT` plus one step.
pub(super) fn step_wait(wait: Duration) -> Duration {
    wait / 4
}

/// Entries of the journal files that one library step reads, before the filter: lines of other
/// units count too. 512 a step keeps a busy host (thousands of lines a second) from making a lag.
pub(super) const BATCH: usize = 512;

/// Library steps in one poll. `BATCH * MAX_STEPS` (16 384) bounds the entries that one poll
/// reads, and so its CPU; the caller pauses 1 s after a poll that reached it.
pub(super) const MAX_STEPS: usize = 32;

/// The queue of each subscription. A step delivers at most `BATCH` entries and each step is
/// drained before the next one, so it never fills; the library drops (never blocks) if it does.
pub(super) const QUEUE: usize = BATCH;

/// The same template for the same device again within this time is one fact: a firmware crash
/// writes many lines, and a driver restarts a crashed firmware a few times in a row.
pub(super) const REPEAT: Duration = Duration::from_secs(10);

/// The keys (template and device, or the alert of an interface) that `REPEAT` keeps. More keys
/// come only from a flood of different driver names; the oldest key of a device that is not
/// monitored is dropped then, so the window of a monitored interface stays.
pub(super) const REPEAT_KEYS: usize = 64;

/// A journal payload is a short log line. The library default (1 MiB) is for any reader.
pub(super) const MAX_DECOMPRESSED_BYTES: usize = 64 * 1024;

/// The journal files kept open at once. The reader opens a file only to read new entries.
pub(super) const MAX_OPEN_FILES: usize = 4;

/// The longest text of a typed field that comes from a message (a driver name).
pub(super) const MAX_TOKEN: usize = 32;
