//! Bounds of the sentinels.

use std::time::Duration;

/// Longest wait of one receive: the task sees a stop request at least this often.
pub(crate) const RECV_TIMEOUT: Duration = Duration::from_millis(500);
/// Receive buffer of one datagram: the kernel builds a uevent in 2 KiB.
pub(crate) const RECV_BUF: usize = 8 * 1024;
/// Socket buffer, so that the burst of a USB hub is not lost while a line is written. The kernel
/// cuts it to `net.core.rmem_max`.
pub(crate) const SOCKET_BUF: usize = 1 << 20;
/// Events of monitored interfaces that can be stored at once: 15 re-plugs.
pub(crate) const BURST_MONITORED: u32 = 30;
/// Other events that can be stored at once. One USB hub with 20 devices sends about 100.
pub(crate) const BURST: u32 = 60;
/// One more event of each bound can be stored each period: at most 8,640 events a day of a source
/// that never stops.
pub(crate) const REFILL_NS: u64 = 10_000_000_000;
/// Longest wait before the count of the events over a bound is stored.
pub(crate) const GAP_REPORT_NS: u64 = 60_000_000_000;
/// The pause between two reads of the PCIe error counters: they move rarely, and a minute is short
/// enough to put them beside an outage.
pub(crate) const PCIE_EVERY_NS: u64 = 60_000_000_000;
