//! Options of one analysis run: thresholds and the session's tick and time zone.

use super::{session_tz, utc};
use crate::model::SessionMeta;
use chrono::FixedOffset;

#[derive(Debug, Clone)]
pub struct Opts {
    /// Bad ticks closer than this are merged into one episode.
    pub merge_gap_s: i64,
    /// The session's debounce in ticks (`Classify::debounce_ticks`): the gateway evidence of a
    /// one-path episode needs at least this many bad ticks, as live (ADR 0010).
    pub debounce_ticks: u32,
    /// Episodes up to this length are micro-drops.
    pub micro_max_s: f64,
    /// Robust z-score threshold for anomalous minutes.
    pub z: f64,
    /// Context window around an episode.
    pub context_s: i64,
    /// Probe interval of the session (from meta.json). One bad tick lasts this long.
    pub tick_s: f64,
    /// A tick with router RTT above this (ms) is a stall ("freezes" without loss).
    pub stall_gw_ms: f64,
    /// A tick with internet RTT above this (ms) is a stall.
    pub stall_net_ms: f64,
    /// Interface traffic (rx+tx, bit/s) above this, outside our speed test, is the host's own
    /// load (updates, backups, downloads): stalls then are not counted as network faults (H4).
    pub self_traffic_bps: f64,
    /// Packets per second (rx+tx) above this are the host's own load too (H16).
    pub self_traffic_pps: f64,
    /// The classifier's loss window in ticks (`Classify::window_ticks`): a `degraded` tick with
    /// own traffic in this window is not network evidence (task 0358).
    pub window_ticks: u32,
    /// UTC offset of the session (`SessionMeta::tz_offset_s`). Hour rows, evening hours, hour
    /// patterns and the times in notes use it. The core never reads the time zone of the host
    /// that runs the analysis, so every host gives the same report.
    pub tz: FixedOffset,
    /// The host hid the router MAC, so the MAC hashes of the session name no router (task 0648).
    pub router_mac_hidden: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            merge_gap_s: lw_model::classify_cfg::MERGE_GAP_S,
            debounce_ticks: lw_model::classify_cfg::DEFAULT_DEBOUNCE_TICKS,
            micro_max_s: 2.5,
            z: 4.0,
            context_s: 60,
            tick_s: 1.0,
            stall_gw_ms: 200.0,
            stall_net_ms: 500.0,
            self_traffic_bps: 10e6,
            self_traffic_pps: 2000.0,
            window_ticks: lw_model::classify_cfg::DEFAULT_WINDOW_TICKS,
            tz: utc(),
            router_mac_hidden: false,
        }
    }
}

impl Opts {
    /// Options for a session, with the probe interval from its stored configuration.
    pub fn for_session(meta: Option<&SessionMeta>) -> Self {
        // The tick length, the merge gap and the debounce of the classifier settings: the
        // classifier of `--reclassify` reads the same values (task 0357).
        let c = super::reclassify::classify_cfg(meta);
        let tick_s = c.tick_s;
        let d = Self::default();
        // A micro-drop is at most two ticks; merging needs at least two ticks of gap.
        Self {
            tick_s,
            micro_max_s: d.micro_max_s.max(2.0 * tick_s + 0.5),
            merge_gap_s: c.merge_gap_s,
            debounce_ticks: c.debounce_ticks,
            window_ticks: c.window_ticks,
            tz: session_tz(meta),
            router_mac_hidden: meta.is_some_and(super::stages::shared_wan::mac_hidden),
            ..d
        }
    }
}
