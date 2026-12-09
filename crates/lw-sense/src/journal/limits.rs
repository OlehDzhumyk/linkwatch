//! The bounds of the journal reader, each with its reason.

use std::time::Duration;

/// The longest wait of one poll for a change of the journal files. Also the stat interval when
/// inotify is not available. A hit must reach the store within a few seconds: the store stamps the
/// `driver_reset` alert when it gets it, and the analyzer counts a reset without a cause only up to
/// 5 s after the outage began (`DRIVER_RESET_MAX_OFFSET_S`). A 10 s poll would miss it.
pub(super) const WAIT: Duration = Duration::from_secs(1);

/// Entries that one library step reads and delivers.
pub(super) const BATCH: usize = 64;

/// Library steps in one poll. `BATCH * STEPS_PER_POLL` (256) bounds the entries of a poll: at one
/// poll a second this is far over the kernel and network-service lines of a normal host, and it
/// bounds the CPU of a burst.
pub(super) const STEPS_PER_POLL: usize = 4;

/// The queue of the subscription. Each step is drained before the next one, so it never fills;
/// the library drops (never blocks) if it does.
pub(super) const QUEUE: usize = BATCH * 2;

/// The same template for the same device again within this time is one fact: a firmware crash
/// writes many lines, and a driver restarts a crashed firmware a few times in a row.
pub(super) const REPEAT: Duration = Duration::from_secs(10);

/// The devices that `REPEAT` keeps. More keys are possible only from a flood of different driver
/// names; the table is cleared then.
pub(super) const REPEAT_KEYS: usize = 64;

/// A journal payload is a short log line. The library default (1 MiB) is for any reader.
pub(super) const MAX_DECOMPRESSED_BYTES: usize = 64 * 1024;

/// The journal files kept open at once. The reader opens a file only to read new entries.
pub(super) const MAX_OPEN_FILES: usize = 4;

/// The longest text of a typed field that comes from a message (a driver name).
pub(super) const MAX_TOKEN: usize = 32;
