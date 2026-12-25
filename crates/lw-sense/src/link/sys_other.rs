//! The pair of `sys.rs` for a system whose interfaces linkwatch does not read yet: nothing is
//! read, so each `Option` is unknown, also the role and the name lists (task 0627) and the link
//! (task 0628).

use super::{ArpEntry, IfaceIndex};
use crate::model::{IfaceRole, LinkState};
use std::net::Ipv4Addr;
use std::path::Path;

/// This system never gives a link, so no path can be measured, also not one with a role in the config.
pub const READS_LINKS: bool = false;

/// Not the state of a missing interface: that would be an outage or an unplugged cable.
pub fn read_with(_iface: &str, _v6: bool) -> Option<LinkState> {
    None
}

pub fn rx_packets(_iface: &str) -> Option<u64> {
    None
}

pub fn detect_role_in(_root: &Path, _iface: &str) -> Option<IfaceRole> {
    None
}

pub(super) fn net_names(_root: &Path) -> Option<Vec<String>> {
    None
}

pub(super) fn physical_names(_root: &Path) -> Option<Vec<String>> {
    None
}

pub(crate) fn read_u64(_p: &Path) -> Option<u64> {
    None
}

/// Never `Gone`: nobody looked, and "gone" is a driver reset ([`super::IfindexWatch`]).
pub fn ifindex_sysfs(_iface: &str) -> IfaceIndex {
    IfaceIndex::Unreadable
}

pub(crate) fn ifindex_in(_root: &Path, _iface: &str) -> IfaceIndex {
    IfaceIndex::Unreadable
}

pub fn arp_entry(_ip: Ipv4Addr, _iface: Option<&str>) -> Option<ArpEntry> {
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
    use crate::link::{IfindexWatch, SYS_NET};

    #[test]
    fn no_read_gives_a_value() {
        let (root, lo) = (Path::new(SYS_NET), Path::new("/sys/class/net/lo"));
        assert_eq!(read_with("lo", true), None, "not a missing interface");
        assert_eq!(read_with("lo", false).is_some(), READS_LINKS, "the constant says what the reader does");
        assert_eq!(detect_role_in(root, "lo"), None, "not Other: nobody looked");
        assert_eq!([net_names(root), physical_names(root)], [None, None], "not an empty list");
        assert_eq!([ifindex_sysfs("lo"), ifindex_in(root, "lo")], [IfaceIndex::Unreadable; 2], "not Gone");
        assert_eq!([rx_packets("lo"), read_u64(&lo.join("ifindex")), index_of("lo").map(u64::from)], [None; 3]);
        assert_eq!([driver_of(lo), name_of(1), arp_entry(Ipv4Addr::LOCALHOST, None).map(|e| e.iface)], [None, None, None]);
        assert_eq!(mac_first_octet(lo), None);
    }

    /// Task 0627: the watch knows an index, then takes what this reader gives. "Gone" was an adapter
    /// reset that nobody saw, and the outage near it got the blame of the host.
    #[test]
    fn the_index_of_this_reader_is_no_driver_reset() {
        let mut watch = IfindexWatch::default();
        assert_eq!(watch.observe("lo", IfaceIndex::Known(1)), None, "the first index");
        for tick in 0..3 {
            assert_eq!(watch.observe("lo", ifindex_sysfs("lo")), None, "tick {tick}");
        }
        // Control: the watch still knows the index, so a real "gone" is a reset.
        assert!(watch.observe("lo", IfaceIndex::Gone).is_some());
    }
}
