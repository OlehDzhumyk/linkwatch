//! The reads of the sentinels on Linux: sysfs, and the owner of an address (`getifaddrs(3)`). The
//! pair for the other systems is `sys_other.rs`.

use super::tunnel::{INTERNET, source_toward};
use std::net::IpAddr;
use std::path::{Path, PathBuf};

/// The text of a file, trimmed.
pub(crate) fn text(file: &Path) -> Option<String> {
    std::fs::read_to_string(file).ok().map(|s| s.trim().to_string())
}

/// The paths in `dir`, in no order. None: it cannot be read.
pub(super) fn entries(dir: &Path) -> Option<Vec<PathBuf>> {
    Some(std::fs::read_dir(dir).ok()?.filter_map(|e| Some(e.ok()?.path())).collect())
}

pub(crate) fn exists(file: &Path) -> bool {
    file.exists()
}

/// The last part of the target of a link (the driver or the bus of a device).
pub(crate) fn link_name(link: &Path) -> Option<String> {
    Some(std::fs::read_link(link).ok()?.file_name()?.to_str()?.to_string())
}

/// The interfaces that the kernel would use for the internet, over IPv4 and IPv6. It follows the
/// policy rules (a VPN with an own routing table). No packet is sent. None: it cannot tell.
pub(crate) fn egress() -> Option<Vec<String>> {
    let mut out = Vec::new();
    for to in INTERNET {
        let Some(source) = source_toward(to).ok()? else { continue };
        out.push(owner_of(source)?);
    }
    Some(out)
}

/// The interface that has the address `ip`.
pub(super) fn owner_of(ip: IpAddr) -> Option<String> {
    let has = |a: &nix::sys::socket::SockaddrStorage| match ip {
        IpAddr::V4(v4) => a.as_sockaddr_in().is_some_and(|s| s.ip() == v4),
        IpAddr::V6(v6) => a.as_sockaddr_in6().is_some_and(|s| s.ip() == v6),
    };
    nix::ifaddrs::getifaddrs().ok()?.find(|i| i.address.as_ref().is_some_and(has)).map(|i| i.interface_name)
}
