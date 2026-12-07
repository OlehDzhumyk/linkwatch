//! Thresholds that the core and a crate which may not depend on the core (an extension) both use,
//! and thresholds that the web UI shows. A threshold that only the core and the support pack use
//! stays in `lw_core::limits`. The web UI keeps no copy: it reads these values from
//! `GET /api/limits` (task 0347).

/// A path with this availability (percent) or more is good; below it, it is not. Owner decision
/// 2026-12-07 (task 0348): one band for the support pack and the web UI. 99.9 % is at most
/// 3.6 s down each hour.
pub const GOOD_AVAILABILITY_PCT: f64 = 99.9;

/// A path below this availability (percent) is poor: more than 36 s down each hour. It is the
/// "bad" colour of the web UI and the "Poor" status of the support pack. Engineering estimate.
pub const POOR_AVAILABILITY_PCT: f64 = 99.0;

/// A Wi-Fi signal below this (dBm) is not good: the web UI colours it as usable and the support
/// pack calls the measuring point "Degraded". Common rule of thumb: -67 dBm is the floor for
/// steady voice and video. Engineering estimate.
pub const DEGRADED_SIGNAL_DBM: f64 = -67.0;

/// A channel with this share of busy airtime (percent) or more is crowded: other senders hold the
/// air half of the time, so a frame often has to wait. Engineering estimate.
pub const BUSY_CROWDED_PCT: f64 = 50.0;

/// A channel with this share of busy airtime (percent) or more is congested: less than a third of
/// the time is left to send. Engineering estimate.
pub const BUSY_CONGESTED_PCT: f64 = 70.0;

/// The web UI colours a drop rate (outages per hour) below this as good: less than one drop in two
/// hours. Engineering estimate. The support pack grades a point with its own, stricter rates.
pub const UI_DROPS_NOTICEABLE_PER_H: f64 = 0.5;

/// The web UI colours a drop rate (outages per hour) of this or more as bad: calls and remote
/// shells break again and again. Engineering estimate.
pub const UI_DROPS_BAD_PER_H: f64 = 2.0;

/// The web UI still colours a session with this many micro-drops, and no network incident, as
/// good: a few short freezes happen on a healthy network. Engineering estimate.
pub const UI_MICRO_DROPS_TOLERATED: u32 = 2;

/// Wi-Fi at this signal or weaker is weak. Common rule of thumb: Wi-Fi gets unreliable at
/// -75 dBm or weaker. Engineering estimate.
pub const WEAK_SIGNAL_DBM: f64 = -75.0;

/// Whether a Wi-Fi signal (dBm) is weak. The limit itself counts as weak (`<=`): the rule of
/// thumb says "-75 dBm or weaker", and the attribution, which decides between a Wi-Fi cause and
/// network blame, always compared this way. The headline, the support pack and the advisor use
/// this function, so at exactly -75 dBm they agree.
#[must_use]
pub fn is_weak_signal(dbm: f64) -> bool {
    dbm <= WEAK_SIGNAL_DBM
}
