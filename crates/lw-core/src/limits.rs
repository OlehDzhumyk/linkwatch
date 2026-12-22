//! Thresholds that more than one part of the core and the support pack use, each with one
//! predicate, so that no two places can compare against the same value in different ways
//! (task 0293). The thresholds of one module only stay in that module's own `limits`.

/// The weak-signal limit lives in lw-model, because the advisor (`lw-router`) uses it too and
/// does not depend on the core (task 0346).
pub use lw_model::limits::{WEAK_SIGNAL_DBM, is_weak_signal};

/// Wi-Fi with this many frame retries per minute or more retries too much: one retry each
/// second on average points to interference or a weak link. Engineering estimate.
pub const HIGH_RETRY_PER_MIN: f64 = 60.0;

/// Whether a Wi-Fi retry rate (per minute) is high. The limit itself counts as high (`>=`), as
/// the weak signal does: a value at the limit is the case the rule names. The anomaly detector
/// and the support pack use this function, so at exactly 60 per minute they agree.
#[must_use]
pub fn is_high_retry_rate(per_min: f64) -> bool {
    per_min >= HIGH_RETRY_PER_MIN
}

/// A DNS server is named dead only after this many queries with no answer. The servers take turns,
/// one query in 5 ticks: with two servers 10 queries are about 100 s of asking on one path, 50 s on
/// two, so one lost reply cannot name a server. Engineering estimate.
pub const MIN_DNS_SERVER_QUERIES: u64 = 10;

/// A path is on another network only after this many `Different` reads of its target in a row
/// (task 0442). One read can come from a half-done DHCP or a stale ARP entry; two reads at the 5 s
/// read interval put the split at most about 10 s after the change. An `Unknown` read counts nothing
/// and resets nothing. Engineering estimate.
pub const CONFIRM_READS: u32 = 2;

/// A point stayed up during an outage of another point only when it is proven up for at least this
/// share of the outage (task 0613). The same share holds for one path by itself (task 0622): a path
/// that corrects a one-path cause in `compare`, and "the cable stayed up" in the support pack.
/// Reason: two points that fail together start and end apart, so a point that was down for more than
/// a small part may have had the same outage; a 5 s outage inside one of 2 hours must not remove the
/// proof. Engineering estimate, not measured.
pub(crate) const STAYED_UP_MIN_SHARE: f64 = 0.9;

/// In `compare` a path that is proven up for more than this share of an outage keeps the outage from
/// being "shared", also when its point did not stay up ([`STAYED_UP_MIN_SHARE`]): the router and the
/// line worked for it (reviews 0613 r1 f1, r2 f1). Reason: the rest of the share above. In a long
/// outage a path that came back a little earlier may have had the same outage. The difference of the
/// clocks in a short outage needs the two limits below. Engineering estimate, not measured.
pub(crate) const PARTLY_UP_MIN_SHARE: f64 = 0.1;

/// Such a path was also really up for longer than this number of clock tolerances (review 0613 r2 f2).
/// Reason: two clocks move the common span by at most one tolerance; the second one is for the ticks at
/// the start and the end. Engineering estimate, not measured.
pub(crate) const PARTLY_UP_MIN_TOLERANCES: i32 = 2;

/// Or it was up for at least this share of the outage: an outage of 3 s is shorter than the limit
/// above, but a failure of 1 s in it is no common outage. Engineering estimate, not measured.
pub(crate) const PARTLY_UP_MIN_SHARE_OF_SHORT: f64 = 0.5;

/// The facts of home mode are unknown when the last read is older than this (H2 and D13 of
/// docs/design/home-mode.md §6). Reason: three reads of the 5 s loop, so one slow or lost read does not
/// end home mode, and a change of the network counts after 15 s at most.
pub const HOME_READ_MAX_AGE_NS: u64 = 15_000_000_000;
