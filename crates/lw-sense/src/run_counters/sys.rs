//! The file reads of the counters on Linux (`/proc`, `/sys`); a number in a file is read by
//! `link::read_u64`. The pair for the other systems is `sys_other.rs`.

use std::path::Path;

pub(super) fn text(file: &Path) -> Option<String> {
    std::fs::read_to_string(file).ok()
}

/// The source is there, also when its read gives an error.
pub(super) fn exists(file: &Path) -> bool {
    file.exists()
}

pub(super) fn is_dir(dir: &Path) -> bool {
    dir.is_dir()
}
