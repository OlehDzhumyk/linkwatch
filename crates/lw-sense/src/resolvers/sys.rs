//! The resolver files of Linux, for the IPv4 and the IPv6 server lists. The pair for the other
//! systems is `sys_other.rs`.

use std::path::Path;

/// The state file of the link `ifindex` in `dir` below `run_systemd` (`/run/systemd`).
pub(crate) fn link_file(run_systemd: &Path, dir: &str, ifindex: u32) -> Option<String> {
    std::fs::read_to_string(run_systemd.join(dir).join(ifindex.to_string())).ok()
}

/// The texts of `/etc/resolv.conf` and of the upstream file of systemd-resolved, without those
/// that cannot be read.
pub(crate) fn resolv_confs() -> Vec<String> {
    ["/etc/resolv.conf", "/run/systemd/resolve/resolv.conf"].iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect()
}
