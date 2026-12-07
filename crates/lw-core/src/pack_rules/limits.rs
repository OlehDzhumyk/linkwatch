//! Thresholds of the pack rules, each with its reason (tasks 0348, 0349).

/// A wired path with this availability (percent) or more is healthy, so it can show that a fault
/// is only on Wi-Fi. At most 18 s down each hour. Engineering estimate.
pub const HEALTHY_WIRED_PCT: f64 = 99.5;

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
