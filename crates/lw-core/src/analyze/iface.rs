//! [`IfaceReport`]: the totals of one path in a report.

use super::*;

#[derive(Debug, Clone, Serialize, Default)]
pub struct IfaceReport {
    pub iface: String,
    /// The analyzer read the power-save state of this path at least once (task 0544, review
    /// 0544 f3). `false` (also the default of a hand-made report) means unknown. Not in the JSON.
    #[serde(skip)]
    pub power_save_read: bool,
    pub role: Option<IfaceRole>,
    pub ticks: u64,
    /// Ticks without link or address (not counted as outages or in availability).
    pub no_link_ticks: u64,
    pub availability_pct: f64,
    pub episodes: u32,
    pub micro_drops: u32,
    pub down_s: f64,
    pub longest_s: f64,
    pub gw_rtt_med: Option<f64>,
    pub net_rtt_med: Option<f64>,
    pub signal_med: Option<f64>,
    pub busy_med: Option<f64>,
    pub speed_med_mbps: Option<f64>,
    pub speed_peak_med_mbps: Option<f64>,
    pub speed_tests: u32,
    pub roams: u32,
    /// Wi-Fi re-associations to the same AP between two polls.
    pub reconnects: u32,
    /// Ticks with very high RTT but no loss (merged into stall episodes).
    pub stalls: u32,
    /// RTT while a speed test was running (latency under load, bufferbloat).
    pub loaded_gw_rtt_med: Option<f64>,
    pub loaded_net_rtt_med: Option<f64>,
    /// Never had a link but had an address without gateway etc.
    pub had_link: bool,
    pub hours: Vec<HourRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bands: Vec<BandStats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_rate_per_min: Option<f64>,
    #[serde(default)]
    pub tx_failed_total: u64,
    #[serde(default)]
    pub beacon_loss_total: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_busy_med: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_net_rtt_p95: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offpeak_net_rtt_p95: Option<f64>,
    #[serde(default)]
    pub wifi_airtime_congestion_stalls: u32,
    /// Seconds with the host's own traffic above `Opts::self_traffic_bps` outside speed tests.
    #[serde(default)]
    pub self_traffic_s: f64,
    /// Stalls during the host's own traffic (not counted in `stalls`).
    #[serde(default)]
    pub self_traffic_stalls: u32,
    /// Ticks in state `Degraded` (loss or latency, not down), without ticks of the monitor's own
    /// load (speed test, scan, overrun, own heavy traffic). Not part of the outage numbers.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub degraded_ticks: u64,
    /// The longest unbroken run of such ticks, in seconds.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub degraded_longest_s: f64,
    /// The measured and the not-measured time of the path (task 0470).
    #[serde(default)]
    pub coverage: Coverage,
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

impl IfaceReport {
    /// A Wi-Fi path with link whose power-save state is not known: "power save off" cannot be
    /// claimed for it (task 0544).
    pub fn power_save_unknown(&self) -> bool {
        self.role == Some(IfaceRole::Wifi) && self.had_link && !self.power_save_read
    }
}
