//! The result of one speed test (`speed` stream), moved out of `model.rs` (task 0428) so that
//! file stays at 500 lines. Same type, same serialized form.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct SpeedResult {
    pub iface: String,
    pub url: String,
    pub bytes: u64,
    pub secs: f64,
    /// Throughput after the TCP warm-up (see `warmup_excluded_s`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mbps: Option<f64>,
    /// Throughput over the whole body, warm-up included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mbps_all: Option<f64>,
    /// Seconds at the start of the body not counted in `mbps`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warmup_excluded_s: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub err: Option<String>,
}
