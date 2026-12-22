//! The addresses of Linux by `getifaddrs(3)`. The pair for the other systems is `sys_other.rs`.

use super::Raw;

pub(super) fn addresses() -> Option<Vec<Raw>> {
    let list = nix::ifaddrs::getifaddrs().ok()?;
    let v4 = |a: &nix::sys::socket::SockaddrStorage| a.as_sockaddr_in().map(|s| s.ip());
    Some(list.filter_map(|i| Some((i.interface_name, i.address.as_ref().and_then(v4)?, i.netmask.as_ref().and_then(v4)))).collect())
}
