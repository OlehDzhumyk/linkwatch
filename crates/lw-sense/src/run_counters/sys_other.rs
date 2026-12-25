//! The pair of `sys.rs` for a system without `/proc` and `/sys`: no source is there, so each counter is unknown. The
//! link and host counters are in `not_seen`; for the sources of task 0683, `reader_state` says it one time for the run.

use std::path::Path;

/// As in `sys.rs`: no such files on this system.
pub(super) const BUILT: bool = false;

pub(super) fn text(_file: &Path) -> Option<String> {
    None
}

pub(super) fn read(_file: &Path) -> std::io::Result<String> {
    Err(std::io::ErrorKind::Unsupported.into())
}

pub(super) fn names(_dir: &Path) -> std::io::Result<Vec<String>> {
    Err(std::io::ErrorKind::Unsupported.into())
}

pub(super) fn device(_path: &Path) -> std::io::Result<(u32, u32)> {
    Err(std::io::ErrorKind::Unsupported.into())
}

pub(super) fn exists(_file: &Path) -> bool {
    false
}

pub(super) fn is_dir(_dir: &Path) -> bool {
    false
}
