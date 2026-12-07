//! The settings of the path classifier (`[classify]` in the config file) and their defaults.
//! A shared type: the config file fills it, the classifier and the reclassifier read it.

use serde::{Deserialize, Serialize};

/// A new state must hold this long (s) before a state change is recorded.
/// Engineering estimate: three seconds hides a single lost burst and still names a real outage
/// within one user-visible freeze.
pub const DEFAULT_DEBOUNCE_S: f64 = 3.0;
/// Loss and latency are judged over this window (s) for `Degraded`.
/// Engineering estimate: long enough for a stable median at one probe per second, short enough
/// to follow a degrading link within half a minute.
pub const DEFAULT_WINDOW_S: f64 = 30.0;
/// The default probe interval (s): the tick length of [`Classify::default`].
pub const DEFAULT_TICK_S: f64 = 1.0;
/// [`DEFAULT_DEBOUNCE_S`] in ticks at the default probe interval (1 s).
pub const DEFAULT_DEBOUNCE_TICKS: u32 = 3;
/// [`DEFAULT_WINDOW_S`] in ticks at the default probe interval (1 s).
pub const DEFAULT_WINDOW_TICKS: u32 = 30;
/// Loss above this share (%) of the window makes a path `Degraded`.
/// Engineering estimate: video calls and games notice 2 % loss; TCP throughput starts to fall.
pub const DEGRADED_LOSS_PCT: f64 = 2.0;
/// A median router RTT above this (ms) makes a path `Degraded`.
/// Engineering estimate: a healthy wired or Wi-Fi hop to the router answers in a few
/// milliseconds; 50 ms means a busy channel or a failing link.
pub const DEGRADED_GW_RTT_MS: f64 = 50.0;
/// Bad ticks of a path closer than this many seconds are one outage (one episode), live and in
/// the analysis. Engineering estimate: a flapping link with calm gaps of a few seconds is one
/// outage for a person; a calm minute starts a new one. At least two ticks ([`merge_gap_s`]).
pub const MERGE_GAP_S: i64 = 5;

/// The merge gap for a probe interval: [`MERGE_GAP_S`], and at least two ticks, so one lost
/// tick never splits an outage.
pub fn merge_gap_s(probe_ms: u64) -> i64 {
    MERGE_GAP_S.max((2.0 * probe_ms as f64 / 1000.0).ceil() as i64)
}

/// A median internet RTT above this (ms) makes a path `Degraded`.
/// Engineering estimate: a typical home line answers in 10–40 ms; 150 ms is felt in calls.
pub const DEGRADED_NET_RTT_MS: f64 = 150.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Classify {
    /// Time in seconds a new state must hold before a state change is recorded (default 3.0).
    /// Independent of the probe interval: the tick count is derived from it.
    /// Precedence: `debounce_s` if set, else the deprecated `debounce` (ticks), else 3.0 s.
    pub debounce_s: Option<f64>,
    /// Time in seconds of the loss/latency window for Degraded (default 30.0).
    /// Precedence: `window_s` if set, else the deprecated `window` (ticks), else 30.0 s.
    pub window_s: Option<f64>,
    /// DEPRECATED. Debounce in probe ticks. Used only when `debounce_s` is not set.
    pub debounce: Option<u32>,
    /// DEPRECATED. Window in probe ticks. Used only when `window_s` is not set.
    pub window: Option<u32>,
    /// Effective debounce in ticks. Computed by `resolve`; not a config key.
    #[serde(skip)]
    pub debounce_ticks: u32,
    /// Effective window in ticks. Computed by `resolve`; not a config key.
    #[serde(skip)]
    pub window_ticks: u32,
    /// Bad ticks closer than this many seconds are one outage ([`merge_gap_s`]). Computed by
    /// `resolve`; not a config key.
    #[serde(skip)]
    pub merge_gap_s: i64,
    /// The tick length in seconds (`intervals.probe_ms`): the classifier reads the tick right
    /// after a long tick by it (`classify::LateTrack`, task 0357). Computed by `resolve`; not a
    /// config key.
    #[serde(skip)]
    pub tick_s: f64,
    pub degraded_loss_pct: f64,
    pub degraded_gw_rtt_ms: f64,
    pub degraded_net_rtt_ms: f64,
}

impl Default for Classify {
    fn default() -> Self {
        Self {
            debounce_s: None,
            window_s: None,
            debounce: None,
            window: None,
            debounce_ticks: DEFAULT_DEBOUNCE_TICKS,
            window_ticks: DEFAULT_WINDOW_TICKS,
            merge_gap_s: MERGE_GAP_S,
            tick_s: DEFAULT_TICK_S,
            degraded_loss_pct: DEGRADED_LOSS_PCT,
            degraded_gw_rtt_ms: DEGRADED_GW_RTT_MS,
            degraded_net_rtt_ms: DEGRADED_NET_RTT_MS,
        }
    }
}

impl Classify {
    pub const DEFAULT_DEBOUNCE_S: f64 = DEFAULT_DEBOUNCE_S;
    pub const DEFAULT_WINDOW_S: f64 = DEFAULT_WINDOW_S;

    /// Effective debounce in seconds (see the precedence rule on the fields).
    pub fn debounce_secs(&self, probe_ms: u64) -> f64 {
        Self::secs(self.debounce_s, self.debounce, Self::DEFAULT_DEBOUNCE_S, probe_ms)
    }

    /// Effective window in seconds (see the precedence rule on the fields).
    pub fn window_secs(&self, probe_ms: u64) -> f64 {
        Self::secs(self.window_s, self.window, Self::DEFAULT_WINDOW_S, probe_ms)
    }

    fn secs(secs: Option<f64>, ticks: Option<u32>, default: f64, probe_ms: u64) -> f64 {
        match (secs, ticks) {
            (Some(s), _) => s,
            (None, Some(t)) => f64::from(t) * probe_ms as f64 / 1000.0,
            (None, None) => default,
        }
    }

    fn to_ticks(secs: f64, probe_ms: u64) -> u32 {
        let tick_s = (probe_ms.max(1)) as f64 / 1000.0;
        // `as` saturates; NaN becomes 0 and is raised to 1. validate() rejects such values.
        ((secs / tick_s).round() as u32).max(1)
    }

    /// Compute the tick counts the classifier uses: max(1, round(seconds / tick_s)), the
    /// merge gap and the tick length.
    pub fn resolve(&mut self, probe_ms: u64) {
        self.debounce_ticks = Self::to_ticks(self.debounce_secs(probe_ms), probe_ms);
        self.window_ticks = Self::to_ticks(self.window_secs(probe_ms), probe_ms);
        self.merge_gap_s = merge_gap_s(probe_ms);
        self.tick_s = probe_ms.max(1) as f64 / 1000.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_use_these_limits() {
        let c = Classify::default();
        assert_eq!((c.debounce_ticks, c.window_ticks), (DEFAULT_DEBOUNCE_TICKS, DEFAULT_WINDOW_TICKS));
        assert_eq!(
            (c.degraded_loss_pct, c.degraded_gw_rtt_ms, c.degraded_net_rtt_ms),
            (DEGRADED_LOSS_PCT, DEGRADED_GW_RTT_MS, DEGRADED_NET_RTT_MS)
        );
        assert_eq!((Classify::DEFAULT_DEBOUNCE_S, Classify::DEFAULT_WINDOW_S), (DEFAULT_DEBOUNCE_S, DEFAULT_WINDOW_S));
    }

    #[test]
    fn default_ticks_match_the_default_seconds_at_one_probe_per_second() {
        let mut c = Classify::default();
        c.resolve(1000);
        assert_eq!((f64::from(c.debounce_ticks), f64::from(c.window_ticks)), (DEFAULT_DEBOUNCE_S, DEFAULT_WINDOW_S));
        assert_eq!((c.debounce_ticks, c.window_ticks), (DEFAULT_DEBOUNCE_TICKS, DEFAULT_WINDOW_TICKS));
        assert_eq!(c.tick_s, DEFAULT_TICK_S);
    }

    /// Task 0357: the tick length is no config key. It is not written, and a config file that
    /// names it is refused.
    #[test]
    fn the_tick_length_is_no_config_key() {
        let mut c = Classify::default();
        c.resolve(5000);
        assert_eq!(c.tick_s, 5.0);
        let json = serde_json::to_value(&c).unwrap();
        assert!(json.get("tick_s").is_none(), "{json}");
        assert!(serde_json::from_value::<Classify>(serde_json::json!({ "tick_s": 5.0 })).is_err());
    }
}
