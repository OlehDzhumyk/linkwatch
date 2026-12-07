//! Tests of `GET /api/limits` (`api/limits.rs`).

use crate::live::Live;
use crate::test_util::*;
use lw_model::limits::{
    BUSY_CONGESTED_PCT, BUSY_CROWDED_PCT, DEGRADED_SIGNAL_DBM, GOOD_AVAILABILITY_PCT, POOR_AVAILABILITY_PCT, UI_DROPS_BAD_PER_H,
    UI_DROPS_NOTICEABLE_PER_H, UI_MICRO_DROPS_TOLERATED, WEAK_SIGNAL_DBM,
};

/// The binding carries types, not values: a UI colour is right only if the API sends the value
/// of the Rust constant that the other surfaces use.
#[tokio::test]
async fn limits_are_the_rust_constants() {
    let d = tempfile::tempdir().unwrap();
    let (addr, _stop) = start(Live::new(), d.path().to_path_buf(), None).await;
    let (code, body) = get(addr, "/api/limits").await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(
        json(&body),
        serde_json::json!({
            "avail_good_pct": GOOD_AVAILABILITY_PCT,
            "avail_poor_pct": POOR_AVAILABILITY_PCT,
            "signal_good_dbm": DEGRADED_SIGNAL_DBM,
            "signal_weak_dbm": WEAK_SIGNAL_DBM,
            "busy_crowded_pct": BUSY_CROWDED_PCT,
            "busy_congested_pct": BUSY_CONGESTED_PCT,
            "drops_noticeable_per_h": UI_DROPS_NOTICEABLE_PER_H,
            "drops_bad_per_h": UI_DROPS_BAD_PER_H,
            "micro_drops_tolerated": UI_MICRO_DROPS_TOLERATED,
        })
    );
}
