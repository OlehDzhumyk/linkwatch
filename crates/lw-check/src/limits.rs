//! The times and counts of the checks, each with its reason.

/// Longest wait for one echo reply. A home router and the first internet targets answer far below
/// it; the run itself waits about as long before it counts a probe as lost.
pub(crate) const PING_TIMEOUT_MS: u64 = 900;

/// Wait before the one repeat of the start check after a failed path. The service starts after
/// `network-online.target`, which does not always wait for a Wi-Fi association or a late adapter;
/// 30 s covers an association and a slow DHCP answer, and a person still looks at the card then.
pub const START_RECHECK_DELAY_S: u64 = 30;
