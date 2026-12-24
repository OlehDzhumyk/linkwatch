//! The resolver files of Linux, for the IPv4 and the IPv6 server lists. The pair for the other
//! systems is `sys_other.rs`.

use super::if_exists;
use std::io;
use std::path::Path;

/// Two views of the resolver configuration: the host file and the upstream file of systemd-resolved.
const RESOLV_CONFS: [&str; 2] = ["/etc/resolv.conf", "/run/systemd/resolve/resolv.conf"];

/// The state file of the link `ifindex` in `dir` below `run_systemd` (`/run/systemd`).
pub(crate) fn link_file(run_systemd: &Path, dir: &str, ifindex: u32) -> Option<String> {
    link_file_read(run_systemd, dir, ifindex).ok().flatten()
}

/// As [`link_file`]. None: there is no such file. An error: there is one, and it cannot be read.
pub(crate) fn link_file_read(run_systemd: &Path, dir: &str, ifindex: u32) -> io::Result<Option<String>> {
    if_exists(std::fs::read_to_string(run_systemd.join(dir).join(ifindex.to_string())))
}

/// The texts of `/etc/resolv.conf` and of the upstream file of systemd-resolved, without those
/// that cannot be read.
pub(crate) fn resolv_confs() -> Vec<String> {
    RESOLV_CONFS.iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect()
}

/// As [`resolv_confs`], and an error when one of the files exists and cannot be read.
pub(crate) fn resolv_confs_read() -> io::Result<Vec<String>> {
    RESOLV_CONFS.iter().filter_map(|p| if_exists(std::fs::read_to_string(p)).transpose()).collect()
}
