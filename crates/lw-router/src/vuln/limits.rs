//! Limits of the CVE check, each with its reason.

/// Data older than this gives no green verdict: NVD gets new RouterOS and OpenWrt records each month
/// (owner's choice 7 of `docs/CVE-ANALYZER.md` §10).
pub const DATA_MAX_AGE_DAYS: i64 = 30;

/// More records than this for one product are not a complete answer. Two full pages of one query are
/// 4000 (spec §7.1), and the largest real product had 195 (OpenWrt, 2026-12-22). Each record costs
/// time in the check and a row in the list, so an answer without a limit could stop a small host.
pub const MAX_RECORDS: usize = 4000;

/// The most version entries that one search for a version to advise reads. Each candidate is judged
/// against each entry of each record, so without a limit the cost grows with the square of the
/// answer: 195 records with 20 different versions each took 35 s of processor time on a laptop. With
/// it the worst case takes 6 s, and the largest real product (OpenWrt, 3971 entries) takes 0.06 s.
/// That product can try 377 candidates, and it has 332 different version texts.
pub const MAX_ADVICE_STEPS: usize = 1_500_000;
