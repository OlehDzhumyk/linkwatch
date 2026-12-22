//! The pair of `sys.rs` for a system whose resolver settings linkwatch does not read yet: no list.

use std::path::Path;

pub(crate) fn link_file(_run_systemd: &Path, _dir: &str, _ifindex: u32) -> Option<String> {
    None
}

/// Empty is "not read" here: the callers use a list of servers and have no other answer. It is
/// empty also where `/etc/resolv.conf` exists: on macOS that file does not hold the servers of each
/// interface.
pub(crate) fn resolv_confs() -> Vec<String> {
    Vec::new()
}
