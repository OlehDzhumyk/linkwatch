//! Thresholds of the pack rules, each with its reason (tasks 0348, 0349, 0367). The limits that the web UI
//! shows too are in `lw_model::limits`; the weak signal and the retry rate are in `crate::limits`.

/// A wired path with this availability (percent) or more is healthy, so it can show that a fault
/// is only on Wi-Fi. At most 18 s down each hour. Engineering estimate.
pub const HEALTHY_WIRED_PCT: f64 = 99.5;

/// A wired path must have measured at least this share (whole percent) of the session to show that
/// the line is healthy (task 0470): a path measured for a short part must not tell a provider that
/// the line is fine. Same value as `STATS_MIN_COVERAGE` of the statistics view: one value for one
/// idea, "enough data".
pub const COVERAGE_MIN_CLAIM_PCT: u64 = 50;

/// A run shorter than this (hours) is too short for a conclusion: readiness is low and the pack
/// warns. It cannot show a fault that comes a few times a day. Engineering estimate.
pub const SHORT_RUN_HOURS: f64 = 2.0;

/// A run at least this long (hours), with two paths to compare, can reach high readiness: it
/// covers more than one part of the day. Engineering estimate.
pub const HIGH_READINESS_HOURS: f64 = 6.0;

/// Two sessions that overlap at least this long (hours), with synced clocks, count as two
/// observers at the same time. Same reason as `SHORT_RUN_HOURS`. Engineering estimate.
pub const MIN_OVERLAP_HOURS: f64 = 2.0;

/// A router audit uptime of this many seconds or more (one hour) shows that the router did not
/// just restart. Engineering estimate.
pub const MIN_ROUTER_UPTIME_S: u64 = 3600;

/// A loaded RTT (ms) at or above this is slow: calls and games stutter from about 150 ms one
/// way (ITU-T G.114). Engineering estimate. It marks a point "degraded" and is the floor of the
/// bufferbloat ask.
pub const SLOW_LOADED_RTT_MS: f64 = 150.0;

/// Loaded RTT this many times the idle RTT is queueing (bufferbloat), not distance. Engineering
/// estimate.
pub const BUFFERBLOAT_RATIO: f64 = 3.0;

/// This many outages per hour or more make a point poor: a call drops at least once an hour.
/// Engineering estimate.
pub const POOR_OUTAGES_PER_H: f64 = 1.0;

/// This many outages per hour or more (one in 4 hours) make a point degraded: a person notices
/// them over an evening. Engineering estimate.
pub const DEGRADED_OUTAGES_PER_H: f64 = 0.25;

/// This many micro-drops per hour or more make a point degraded. A micro-drop is short, so only
/// a frequent one matters. Engineering estimate.
pub const DEGRADED_MICRO_PER_H: f64 = 1.0;
