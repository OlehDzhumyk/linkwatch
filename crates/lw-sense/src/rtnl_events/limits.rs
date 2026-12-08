//! Bounds of the rtnetlink listener.

use std::time::Duration;

/// Longest wait of one receive: the task sees a stop request at least this often.
pub(crate) const RECV_TIMEOUT: Duration = Duration::from_millis(500);
/// Send and receive timeout of a snapshot request, as `wifi::NL_TIMEOUT`.
pub(crate) const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(2);
/// Receive buffer: larger than any rtnetlink datagram of a home host.
pub(crate) const RECV_BUF: usize = 64 * 1024;
/// Most datagrams of one snapshot reply: a broken stream cannot loop for ever.
pub(crate) const SNAPSHOT_DATAGRAMS: usize = 4096;
/// Events that can be stored at once. One link loss with its address, route and neighbour changes
/// is about 10 events, so several of them in a row fit.
pub(crate) const BURST: u32 = 60;
/// One more event can be stored each period. A source that never stops then writes at most
/// 8,640 events a day, and needs hours to push the other events out of the live ring.
pub(crate) const REFILL_NS: u64 = 10_000_000_000;
/// Longest wait before the count of the events over the bound is stored.
pub(crate) const GAP_REPORT_NS: u64 = 60_000_000_000;
