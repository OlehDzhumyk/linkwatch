//! Numbers of the bundle rules of the retention pass (task 0326 round 2d), each with its reason.

/// Unread bundles older than this many days are deleted (ADR 0013 D3 step 4.2, D7), also with
/// `max_bytes = 0`: free space is then not their only limit, and one year is the long memory of a
/// canary that no person opened.
pub(crate) const UNREAD_BUNDLE_MAX_DAYS: u32 = 365;
