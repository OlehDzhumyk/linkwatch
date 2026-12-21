//! The pair of `sys.rs` for a system without the systemd journal and sysfs. `Reader::open` says
//! `not_linux` there.

use std::path::{Path, PathBuf};

pub fn default_dirs() -> Vec<PathBuf> {
    Vec::new()
}

pub(super) fn ifindex(_dir: &Path) -> Option<u32> {
    None
}

pub(super) fn link_name(_path: &Path) -> Option<String> {
    None
}
