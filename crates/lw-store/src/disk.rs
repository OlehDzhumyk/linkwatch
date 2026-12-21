//! Free space of the data directory (statvfs, Unix only) and what the writer stores for it.

use crate::model::{Storage, Stream};
use std::path::Path;

/// Bytes available to unprivileged users on the file system that holds `path`.
/// `None` when the call fails (the caller keeps its previous disk mode).
#[cfg(unix)]
#[expect(clippy::useless_conversion, reason = "the statvfs field widths differ between Linux and macOS")]
pub fn free_bytes(path: &Path) -> Option<u64> {
    let st = nix::sys::statvfs::statvfs(path).ok()?;
    Some(u64::from(st.blocks_available()).saturating_mul(u64::from(st.fragment_size())))
}

/// Not read on this OS, so `None`: never a made-up value.
#[cfg(not(unix))]
pub fn free_bytes(_path: &Path) -> Option<u64> {
    None
}

/// What the writer stores, decided from free disk space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiskMode {
    Normal,
    /// Below `min_free_bytes`: drop samples and Wi-Fi records, keep events and speed tests.
    EventsOnly,
    /// Below `critical_free_bytes`: write nothing (live feed still works).
    Stopped,
}

impl DiskMode {
    pub(crate) fn name(self) -> &'static str {
        match self {
            DiskMode::Normal => "normal",
            DiskMode::EventsOnly => "events_only",
            DiskMode::Stopped => "stopped",
        }
    }

    pub(crate) fn allows(self, s: Stream) -> bool {
        match self {
            DiskMode::Normal => true,
            DiskMode::EventsOnly => matches!(s, Stream::Events | Stream::Speed),
            DiskMode::Stopped => false,
        }
    }

    pub(crate) fn classify(free: u64, cfg: &Storage) -> Self {
        if free < cfg.critical_free_bytes {
            DiskMode::Stopped
        } else if free < cfg.min_free_bytes {
            DiskMode::EventsOnly
        } else {
            DiskMode::Normal
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_dir_has_free_space() {
        let d = tempfile::tempdir().unwrap();
        assert!(free_bytes(d.path()).unwrap() > 0);
        assert!(free_bytes(Path::new("/definitely/not/here")).is_none());
    }
}
