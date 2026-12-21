//! What the writer and the retention pass take from outside, so that a test can replace it.

use crate::{Clock, SystemClock, compress, disk, limits, retention};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// True while a time daemon proves that the clock is in sync (ADR 0013 D3 guard 2); "unknown" is
/// false. Each retention pass calls it, on a blocking thread: NTP often syncs after the open.
pub type SyncCheck = Arc<dyn Fn() -> bool + Send + Sync>;
pub(crate) type FreeSpaceFn = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;
pub(crate) type CompressFn = Arc<dyn Fn(&Path) -> io::Result<PathBuf> + Send + Sync>;

/// Replaceable dependencies of the writer.
#[derive(Clone)]
pub(crate) struct Hooks {
    pub clock: Arc<dyn Clock>,
    pub free_space: FreeSpaceFn,
    pub disk_check_every: Duration,
    /// Gzips one day file (`compress::compress_file`).
    pub compress: CompressFn,
    /// How long `close` waits for the compression that runs (`limits::CLOSE_COMPRESS_WAIT`).
    pub close_wait: Duration,
    /// How long the writer waits for a compression of a file it opens (`OPEN_COMPRESS_WAIT`).
    pub open_wait: Duration,
    pub retention: retention::Hooks,
}

impl Hooks {
    /// The real dependencies. Only the caller knows the time daemon, so `synced` has no default.
    pub(crate) fn new(synced: SyncCheck) -> Self {
        Self {
            clock: Arc::new(SystemClock),
            free_space: Arc::new(disk::free_bytes),
            disk_check_every: Duration::from_secs(10),
            compress: Arc::new(compress::compress_file),
            close_wait: limits::CLOSE_COMPRESS_WAIT,
            open_wait: limits::OPEN_COMPRESS_WAIT,
            retention: retention::Hooks::new(synced),
        }
    }
}

/// Tests only: a clock that is never in sync, so no age deletion.
#[cfg(test)]
impl Default for Hooks {
    fn default() -> Self {
        Self::new(Arc::new(|| false))
    }
}
