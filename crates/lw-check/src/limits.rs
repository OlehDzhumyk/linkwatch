//! The times and counts of the checks, each with its reason.

/// Longest wait for one echo reply. A home router and the first internet targets answer far below
/// it; the run itself waits about as long before it counts a probe as lost.
pub(crate) const PING_TIMEOUT_MS: u64 = 900;

/// Echoes of the burst that looks for replies on another interface. Enough to stand out above the
/// traffic of the running monitor in one `PING_TIMEOUT_MS`.
pub(crate) const PROOF_BURST: usize = 20;

/// Extra packets on another interface that count as the replies of the burst. A router or the host
/// can drop some of the 20; home traffic does not normally change by 15 packets from one window of
/// under a second to the next.
pub(crate) const PROOF_BURST_MIN: u64 = 15;

/// Wait before the one repeat of the start check after a failed path. The service starts after
/// `network-online.target`, which does not always wait for a Wi-Fi association or a late adapter;
/// 30 s covers an association and a slow DHCP answer, and a person still looks at the card then.
pub const START_RECHECK_DELAY_S: u64 = 30;
