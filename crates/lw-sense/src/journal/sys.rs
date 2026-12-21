//! The journal directories and the sysfs reads of Linux. The pair for the other systems is
//! `sys_other.rs`.

use std::path::{Path, PathBuf};

/// The journal directories of a Linux host: the volatile one first, then the persistent one.
pub fn default_dirs() -> Vec<PathBuf> {
    vec![PathBuf::from("/run/log/journal"), PathBuf::from("/var/log/journal")]
}

/// The kernel index of the interface with the sysfs directory `dir`.
pub(super) fn ifindex(dir: &Path) -> Option<u32> {
    std::fs::read_to_string(dir.join("ifindex")).ok()?.trim().parse().ok()
}

/// The last part of the target of a link.
pub(super) fn link_name(path: &Path) -> Option<String> {
    let target = std::fs::read_link(path).ok()?;
    Some(target.file_name()?.to_str()?.to_string())
}
