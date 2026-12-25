//! The sysfs counters and link settings of one interface.

use super::sys;
use crate::link::{read_u64, valid_name};
use std::path::Path;

/// The raw values of one interface now. None: the file is not there or not readable.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinkRead {
    pub ifindex: Option<u64>,
    pub carrier_changes: Option<u64>,
    pub rx_errors: Option<u64>,
    pub tx_errors: Option<u64>,
    pub rx_dropped: Option<u64>,
    pub tx_dropped: Option<u64>,
    pub rx_crc_errors: Option<u64>,
    pub rx_frame_errors: Option<u64>,
    pub tx_packets: Option<u64>,
    /// Multicast packets received.
    pub rx_multicast: Option<u64>,
    /// Negotiated speed. The kernel gives an error or -1 without a carrier and on Wi-Fi.
    pub speed_mbps: Option<u32>,
    pub duplex: Option<String>,
}

impl LinkRead {
    /// The values below `base`, the sysfs directory of the interface.
    pub fn read(base: &Path) -> Self {
        let stats = base.join("statistics");
        let stat = |name: &str| read_u64(&stats.join(name));
        let text = |name: &str| sys::text(&base.join(name)).map(|s| s.trim().to_string());
        Self {
            ifindex: read_u64(&base.join("ifindex")),
            carrier_changes: read_u64(&base.join("carrier_changes")),
            rx_errors: stat("rx_errors"),
            tx_errors: stat("tx_errors"),
            rx_dropped: stat("rx_dropped"),
            tx_dropped: stat("tx_dropped"),
            rx_crc_errors: stat("rx_crc_errors"),
            rx_frame_errors: stat("rx_frame_errors"),
            tx_packets: stat("tx_packets"),
            rx_multicast: stat("multicast"),
            speed_mbps: text("speed").and_then(|s| s.parse().ok()).filter(|v| *v > 0),
            duplex: text("duplex"),
        }
    }

    /// The values of `iface` below `root`. None: no such interface.
    pub(super) fn of(root: &Path, iface: &str) -> Option<Self> {
        let base = root.join("sys/class/net").join(iface);
        (valid_name(iface) && sys::is_dir(&base)).then(|| Self::read(&base))
    }
}
