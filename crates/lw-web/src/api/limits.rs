//! `GET /api/limits`: the thresholds behind the colours and the tips of the web UI.

use super::json_body;
use axum::response::Response;
use lw_model::limits::{
    BUSY_CONGESTED_PCT, BUSY_CROWDED_PCT, DEGRADED_SIGNAL_DBM, GOOD_AVAILABILITY_PCT, POOR_AVAILABILITY_PCT, UI_DROPS_BAD_PER_H,
    UI_DROPS_NOTICEABLE_PER_H, UI_MICRO_DROPS_TOLERATED, WEAK_SIGNAL_DBM,
};
use serde::Serialize;

/// `GET /api/limits`: the thresholds that the web UI shows, so that it keeps no copy of them.
/// Availability and airtime in percent, signal in dBm, drops per hour, micro-drops per session
/// (`lw_model::limits` gives each reason).
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct Limits {
    pub avail_good_pct: f64,
    pub avail_poor_pct: f64,
    pub signal_good_dbm: f64,
    pub signal_weak_dbm: f64,
    pub busy_crowded_pct: f64,
    pub busy_congested_pct: f64,
    pub drops_noticeable_per_h: f64,
    pub drops_bad_per_h: f64,
    pub micro_drops_tolerated: u32,
}

const LIMITS: Limits = Limits {
    avail_good_pct: GOOD_AVAILABILITY_PCT,
    avail_poor_pct: POOR_AVAILABILITY_PCT,
    signal_good_dbm: DEGRADED_SIGNAL_DBM,
    signal_weak_dbm: WEAK_SIGNAL_DBM,
    busy_crowded_pct: BUSY_CROWDED_PCT,
    busy_congested_pct: BUSY_CONGESTED_PCT,
    drops_noticeable_per_h: UI_DROPS_NOTICEABLE_PER_H,
    drops_bad_per_h: UI_DROPS_BAD_PER_H,
    micro_drops_tolerated: UI_MICRO_DROPS_TOLERATED,
};

/// The values do not change while the process runs: the UI asks once.
pub(super) async fn limits() -> Response {
    json_body(&LIMITS)
}
