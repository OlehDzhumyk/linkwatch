//! The ping group of a Linux host.

use crate::read_trim;

/// `net.ipv4.ping_group_range`, the group of this process, and whether it is root.
pub(super) fn read() -> Option<(String, u32, bool)> {
    let range = read_trim("/proc/sys/net/ipv4/ping_group_range")?;
    Some((range, nix::unistd::getgid().as_raw(), nix::unistd::geteuid().is_root()))
}
