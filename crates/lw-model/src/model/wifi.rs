//! Wi-Fi records: station statistics, channel survey and load, and scan results.

use super::*;

/// Wi-Fi station statistics (nl80211 GET_STATION + GET_INTERFACE).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct WifiStation {
    pub iface: String,
    pub connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bssid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ssid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub freq_mhz: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width_mhz: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signal_dbm: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signal_avg_dbm: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_bitrate_mbps: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rx_bitrate_mbps: Option<f64>,
    /// Counters are cumulative as reported by the driver.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_retries: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_failed: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beacon_loss: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connected_s: Option<u32>,
    /// Whether Wi-Fi client power-save is currently enabled on the interface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_save: Option<bool>,
}

/// Channel survey for one frequency (nl80211 GET_SURVEY). Times are cumulative ms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct SurveyEntry {
    pub freq_mhz: u32,
    /// True for the channel the interface currently uses.
    pub in_use: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub noise_dbm: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub busy_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rx_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_ms: Option<u64>,
}

/// Derived utilisation over the interval between two surveys of the in-use channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct ChannelLoad {
    pub iface: String,
    pub freq_mhz: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub noise_dbm: Option<i32>,
    /// Percent of time the medium was busy (any source).
    pub busy_pct: f64,
    /// Percent of time receiving frames (all, not only ours).
    pub rx_pct: f64,
    /// Percent of time we transmitted.
    pub tx_pct: f64,
    pub interval_ms: u64,
}

/// One neighbouring network from a scan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct ScanBss {
    pub bssid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ssid: Option<String>,
    pub freq_mhz: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<u32>,
    /// Advertised channel width in MHz parsed from beacon/probe-response IEs (20/40/80/160).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mhz: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signal_dbm: Option<f64>,
    /// Milliseconds since the BSS was last seen, as reported by the kernel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seen_ms_ago: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub associated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub security: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub wps: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pmf: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScanReport {
    pub iface: String,
    pub bss: Vec<ScanBss>,
    /// True when results come from a scan we triggered, false when only cached.
    pub fresh: bool,
}
