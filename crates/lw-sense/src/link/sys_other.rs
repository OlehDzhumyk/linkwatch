//! The pair of `sys.rs` for a system whose interfaces linkwatch does not read yet: nothing is
//! read, so each `Option` is unknown. [`LinkState`], [`IfaceRole`] and the name list have no
//! "unknown" (task 0405): they keep the value of a missing interface.

use crate::model::{IfaceRole, LinkState};
use std::net::Ipv4Addr;
use std::path::Path;

/// No interface is read: the state of a missing one.
pub fn read_with(_iface: &str, _v6: bool) -> LinkState {
    LinkState::default()
}

pub fn rx_packets(_iface: &str) -> Option<u64> {
    None
}

pub fn detect_role_in(_root: &Path, _iface: &str) -> IfaceRole {
    IfaceRole::Other
}

pub(super) fn net_names(_root: &Path) -> Vec<String> {
    Vec::new()
}

pub(super) fn physical_names(_root: &Path) -> Vec<String> {
    Vec::new()
}

pub(crate) fn read_u64(_p: &Path) -> Option<u64> {
    None
}

pub fn ifindex_sysfs(_iface: &str) -> Option<u32> {
    None
}

pub fn arp_mac(_ip: Ipv4Addr, _iface: Option<&str>) -> Option<String> {
    None
}

pub fn dhcp_server(_iface: &str) -> Option<Ipv4Addr> {
    None
}

pub(super) fn driver_of(_iface_dir: &Path) -> Option<String> {
    None
}

pub(super) fn mac_first_octet(_iface_dir: &Path) -> Option<u8> {
    None
}

pub(crate) fn index_of(_iface: &str) -> Option<u32> {
    None
}

pub(crate) fn name_of(_index: u32) -> Option<String> {
    None
}

/// Portable code, so the Linux CI runs this test, on a host that has all of these.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::SYS_NET;

    #[test]
    fn no_read_gives_a_value() {
        let (root, lo) = (Path::new(SYS_NET), Path::new("/sys/class/net/lo"));
        assert_eq!(read_with("lo", true), LinkState::default());
        assert_eq!((detect_role_in(root, "lo"), physical_names(root)), (IfaceRole::Other, Vec::new()));
        assert_eq!(net_names(root), Vec::<String>::new());
        let numbers = [rx_packets("lo"), read_u64(&lo.join("ifindex")), ifindex_sysfs("lo").map(u64::from), index_of("lo").map(u64::from)];
        assert_eq!(numbers, [None; 4]);
        assert_eq!([driver_of(lo), name_of(1), arp_mac(Ipv4Addr::LOCALHOST, None)], [None, None, None]);
        assert_eq!((dhcp_server("lo"), mac_first_octet(lo)), (None, None));
    }
}
