//! Thresholds that only the support pack uses, each with its reason (task 0131). The limits that
//! the core shares with the pack (weak signal, retry rate) stay in `lw_core::limits`.

/// A point below this availability (percent) is poor: more than 36 s down each hour. The same
/// floor as the "bad" colour of `availTone` in `status.ts`. Engineering estimate. The "good"
/// band is `lw_model::limits::GOOD_AVAILABILITY_PCT`.
pub(crate) const POOR_AVAILABILITY_PCT: f64 = 99.0;

/// This many outages per hour or more make a point poor: a call drops at least once an hour.
/// Engineering estimate.
pub(crate) const POOR_OUTAGES_PER_H: f64 = 1.0;

/// This many outages per hour or more (one in 4 hours) make a point degraded: a person notices
/// them over an evening. Engineering estimate.
pub(crate) const DEGRADED_OUTAGES_PER_H: f64 = 0.25;

/// This many micro-drops per hour or more make a point degraded. A micro-drop is short, so only
/// a frequent one matters. Engineering estimate.
pub(crate) const DEGRADED_MICRO_PER_H: f64 = 1.0;

/// A run shorter than this (hours) is too short for a conclusion: readiness is low and the pack
/// warns. It cannot show a fault that comes a few times a day. Engineering estimate.
pub(crate) const SHORT_RUN_HOURS: f64 = 2.0;

/// A run at least this long (hours), with two paths to compare, can reach high readiness: it
/// covers more than one part of the day. Engineering estimate.
pub(crate) const HIGH_READINESS_HOURS: f64 = 6.0;

/// Two sessions that overlap at least this long (hours), with synced clocks, count as two
/// observers at the same time. Same reason as `SHORT_RUN_HOURS`. Engineering estimate.
pub(crate) const MIN_OVERLAP_HOURS: f64 = 2.0;

/// A router audit uptime of this many seconds or more (one hour) shows that the router did not
/// just restart. Engineering estimate.
pub(crate) const MIN_ROUTER_UPTIME_S: u64 = 3600;

/// A Wi-Fi signal below this (dBm) makes a measuring point "degraded", not "good". Common rule
/// of thumb: -67 dBm is the floor for steady voice and video. Engineering estimate. The web UI
/// keeps its own copy in `status.ts` (`sigTone`).
pub(crate) const DEGRADED_SIGNAL_DBM: f64 = -67.0;

/// A loaded RTT (ms) at or above this is slow: calls and games stutter from about 150 ms one
/// way (ITU-T G.114). Engineering estimate. It marks a point "degraded" and is the floor of the
/// bufferbloat ask.
pub(crate) const SLOW_LOADED_RTT_MS: f64 = 150.0;

/// Loaded RTT this many times the idle RTT is queueing (bufferbloat), not distance. Engineering
/// estimate.
const BUFFERBLOAT_RATIO: f64 = 3.0;

/// Whether the loaded RTT peak (ms) shows bufferbloat: slow, and (when the idle RTT is known)
/// several times the idle RTT.
pub(crate) fn is_bufferbloat(loaded_peak_ms: f64, idle_ms: Option<f64>) -> bool {
    loaded_peak_ms >= SLOW_LOADED_RTT_MS && idle_ms.is_none_or(|idle| loaded_peak_ms >= idle * BUFFERBLOAT_RATIO)
}
