//! The times and counts of the checks, each with its reason.

/// Longest wait for one echo reply. A home router and the first internet targets answer far below
/// it; the run itself waits about as long before it counts a probe as lost.
pub(crate) const PING_TIMEOUT_MS: u64 = 900;
