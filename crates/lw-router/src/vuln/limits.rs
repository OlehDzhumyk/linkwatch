//! Limits of the CVE check, each with its reason.

/// Data older than this gives no green verdict: NVD gets new RouterOS and OpenWrt records each month
/// (owner's choice 7 of `docs/CVE-ANALYZER.md` §10).
pub const DATA_MAX_AGE_DAYS: i64 = 30;
