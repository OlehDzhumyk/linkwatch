//! The directory reads of the reset watch on Linux (sysfs). The pair is `sys_other.rs`.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The names in `dir`. None: it cannot be read.
pub(super) fn names(dir: &Path) -> Option<HashSet<OsString>> {
    Some(std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok()).map(|e| e.file_name()).collect())
}

/// The path of a device behind its links.
pub(super) fn real_path(link: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(link).ok()
}
