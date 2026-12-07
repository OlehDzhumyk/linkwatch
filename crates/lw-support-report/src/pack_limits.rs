//! Thresholds that only the support pack uses, each with its reason (task 0131). The limits that
//! the core shares with the pack (weak signal, retry rate) stay in `lw_core::limits`.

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
