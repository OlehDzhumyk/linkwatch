//! The neighbour table of Linux. The pair for the other systems is `sys_other.rs`.

/// The text of `/proc/net/arp`.
pub(super) async fn arp_table() -> Option<String> {
    tokio::fs::read_to_string("/proc/net/arp").await.ok()
}
