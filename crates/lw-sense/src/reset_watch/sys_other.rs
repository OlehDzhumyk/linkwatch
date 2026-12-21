//! The pair of `sys.rs` for a system without sysfs: nothing is read.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub(super) fn names(_dir: &Path) -> Option<HashSet<OsString>> {
    None
}

pub(super) fn real_path(_link: &Path) -> Option<PathBuf> {
    None
}
