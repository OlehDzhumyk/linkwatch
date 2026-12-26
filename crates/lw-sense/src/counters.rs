//! Cumulative traffic counters of an interface and their change between two ticks.

use crate::link::{SYS_NET, read_u64, valid_name};
use std::path::Path;

/// The counters since the kernel made the interface. `None`: the read failed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Counters {
    rx_bytes: Option<u64>,
    tx_bytes: Option<u64>,
    packets: Option<u64>,
}

/// What passed between two reads of [`Counters`]. `None`: one of the two reads failed, or it is the
/// first one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Traffic {
    pub rx_bytes: Option<u64>,
    pub tx_bytes: Option<u64>,
    /// Packets received and sent.
    pub packets: Option<u64>,
}

impl Traffic {
    /// The received and sent bytes for the stored sample. Linux writes a number also for a read that
    /// failed: 0, as always, so its line does not change and an older version reads it
    /// (docs/design/platform-signals.md 5.2). Another system keeps "not read".
    pub fn stored_bytes(&self) -> [Option<u64>; 2] {
        [self.rx_bytes, self.tx_bytes].map(|b| stored(cfg!(target_os = "linux"), b))
    }
}

/// [`Traffic::stored_bytes`] of one counter; `linux`: a Linux host writes the line.
fn stored(linux: bool, bytes: Option<u64>) -> Option<u64> {
    if linux { Some(bytes.unwrap_or(0)) } else { bytes }
}

impl Counters {
    /// Reads the counters of `iface`.
    pub fn read(iface: &str) -> Self {
        if !valid_name(iface) {
            return Self::default();
        }
        Self::read_in(&Path::new(SYS_NET).join(iface).join("statistics"))
    }

    fn read_in(dir: &Path) -> Self {
        let get = |name: &str| read_u64(&dir.join(name));
        Self {
            rx_bytes: get("rx_bytes"),
            tx_bytes: get("tx_bytes"),
            packets: get("rx_packets").zip(get("tx_packets")).map(|(r, t)| r.saturating_add(t)),
        }
    }

    /// The traffic since `prev`.
    pub fn since(self, prev: Option<Self>) -> Traffic {
        let prev = prev.unwrap_or_default();
        let delta = |now: Option<u64>, prev: Option<u64>| now.zip(prev).map(|(n, p)| n.saturating_sub(p));
        Traffic {
            rx_bytes: delta(self.rx_bytes, prev.rx_bytes),
            tx_bytes: delta(self.tx_bytes, prev.tx_bytes),
            packets: delta(self.packets, prev.packets),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_read_gives_unknown_traffic_and_not_the_whole_counter() {
        let dir = std::env::temp_dir().join(format!("lw-sense-counters-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let read = |value: Option<u64>| {
            for name in ["rx_bytes", "tx_bytes", "rx_packets", "tx_packets"] {
                match value {
                    Some(v) => std::fs::write(dir.join(name), format!("{v}\n")).unwrap(),
                    None => drop(std::fs::remove_file(dir.join(name))),
                }
            }
            Counters::read_in(&dir)
        };
        let (failed, good, later) = (read(None), read(Some(5_000_000_000)), read(Some(5_000_000_100)));
        std::fs::remove_dir_all(&dir).unwrap();
        let nothing = Traffic { rx_bytes: None, tx_bytes: None, packets: None };
        assert_eq!(good.since(Some(failed)), nothing, "the read before failed");
        assert_eq!(failed.since(Some(good)), nothing, "this read failed");
        assert_eq!(good.since(None), nothing, "the first tick");
        assert_eq!(later.since(Some(good)), Traffic { rx_bytes: Some(100), tx_bytes: Some(100), packets: Some(200) });
        assert_eq!(later.since(Some(later)).rx_bytes, Some(0), "0 bytes that were read are not unknown");
    }

    /// Task 0628: a Linux line keeps its numbers; only another system stores "not read".
    #[test]
    fn a_linux_line_always_has_a_number_of_bytes() {
        assert_eq!([Some(7), Some(0), None].map(|b| stored(true, b)), [Some(7), Some(0), Some(0)]);
        assert_eq!([Some(7), Some(0), None].map(|b| stored(false, b)), [Some(7), Some(0), None]);
    }
}
