//! Limits of the CVE check, each with its reason.

/// Data older than this gives no green verdict: NVD gets new RouterOS and OpenWrt records each month
/// (owner's choice 7 of `docs/CVE-ANALYZER.md` §10).
pub const DATA_MAX_AGE_DAYS: i64 = 30;

/// More records than this for one product are not a complete answer. Two full pages of one query are
/// 4000 (spec §7.1), and the largest real product had 195 (OpenWrt, 2026-12-22). Each record costs
/// time in the check and a row in the list, so an answer without a limit could stop a small host.
pub const MAX_RECORDS: usize = 4000;

/// The most parts of all records of one product: configurations, nodes, entries, items, versions and
/// CPE names. Without it, records of many empty parts can fill the memory: a part of 3 bytes in an
/// answer needs up to 150 bytes. The largest real product had 6248 (OpenWrt, 2026-12-22).
pub const MAX_PARTS: usize = 50_000;

/// A longer text in a field that a rule reads makes the record unreadable. Without it one text can
/// cost as much time as an answer. The longest real one had 514 bytes (a CNA `product`, 2026-12-22).
pub const MAX_TEXT_BYTES: usize = 2048;

/// The most parts that one search for a version to advise reads. Each candidate is judged against
/// each part of each record, so without a limit the cost grows with the square of the answer: 195
/// records with 20 different versions each took 35 s of processor time on a laptop. The real products
/// are far below it (2026-12-22): OpenWrt has 6248 parts and 9 candidates, so it can try 160, and
/// RouterOS has 886 parts and 39 candidates.
pub const MAX_ADVICE_STEPS: usize = 1_000_000;
