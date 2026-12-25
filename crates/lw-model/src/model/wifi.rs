//! Wi-Fi records: station statistics, channel survey and load, and scan results.

use super::radio_facts::TxClassCounts;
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
    /// MCS of the TX rate (HT index 8-31 is stored as `idx % 8`, so MCS compares at the same NSS).
    /// Absent when the driver reports a legacy rate or no MCS (brcmfmac).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_mcs: Option<u8>,
    /// Spatial streams of the TX rate (HT: `idx / 8 + 1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_nss: Option<u8>,
    /// Channel width of the TX rate in MHz, from the rate's own width flags (not the interface
    /// width). Only with an MCS; 20 when the MCS has no width flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_rate_width_mhz: Option<u16>,
    /// Throughput the driver expects, Mbit/s (kernel kbit/s divided by 1000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_tput_mbps: Option<f64>,
    /// Beacons received since the association (cumulative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beacon_rx: Option<u64>,
    /// Frames the station dropped for no named reason (cumulative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_drop_misc: Option<u64>,
    /// Signal per antenna chain in dBm, in chain order, at most 4 values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_signal_dbm: Option<Vec<i32>>,
    /// Milliseconds since the AP last sent a frame to us or we to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inactive_ms: Option<u32>,
    /// Frames received with a bad checksum (cumulative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fcs_errors: Option<u32>,
    /// Frames sent to the access point since the association, as the driver counts them: the base of `tx_retries`
    /// and `tx_failed`. Those two count the parts of a frame, so a share can pass 100 %. 32 bits: after 4294967295
    /// comes 0. A new association starts it again, also one with the same `bssid`. Compare two lines only
    /// when `connected_s` increased by the time between them (allow some seconds). A `reconnect` or `roam` event between
    /// them says the same: a new start.
    /// Absent: the driver does not give it, never 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_packets: Option<u32>,
    /// Frames received from the access point since the association. Same limits and same "absent" as `tx_packets`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_packets: Option<u32>,
    /// Bytes sent to the access point since the association (64 bits). Absent: the driver does not give it, or it gives
    /// only the 32-bit counter (`brcmfmac`), which wraps at 4 GiB and is not stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_bytes: Option<u64>,
    /// Bytes received from the access point since the association. Same "absent" as `tx_bytes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_bytes: Option<u64>,
    /// MCS of the received rate, in the form of `tx_mcs`. Absent: a legacy rate, or the driver gives no MCS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_mcs: Option<u8>,
    /// Spatial streams of the received rate. Absent: as `rx_mcs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_nss: Option<u8>,
    /// Channel width of the received rate in MHz, from its own width flags. Absent: no MCS, or the frame used only a
    /// part of the channel (an OFDMA resource unit) or a 5 or 10 MHz channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_rate_width_mhz: Option<u16>,
    /// Guard interval of the received rate in nanoseconds: 400, 800, 1600 or 3200. Absent: no MCS, or the driver does
    /// not give it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_guard_ns: Option<u16>,
    /// Average signal per antenna chain in dBm, in the order of `chain_signal_dbm`, at most 4 values. The position is
    /// not the number of the antenna when the driver skips one. Absent: the driver does not give it for each chain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_signal_avg_dbm: Option<Vec<i32>>,
    /// Whether the connection uses WMM (priority classes). Absent: the driver does not say it, never "off".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wmm: Option<bool>,
    /// Whether management frames are protected (802.11w). Absent: the driver does not say it, never "off".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mfp: Option<bool>,
    /// Whether the network uses the short slot time. Absent: the driver does not say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_slot: Option<bool>,
    /// Beacons from one DTIM to the next one. Absent: the driver does not give it, or did not learn it yet (the kernel
    /// then says 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dtim_period: Option<u8>,
    /// Frames sent per priority class since the association: the base of the two fields below. A 0 of one
    /// class is a count, with one limit: when the driver sends frames past the per-class count, the first lines after
    /// an association can, rarely, have counts that are too low, also 0. Compare with later lines of the same
    /// association: if they have no counts, do not use the first ones.
    /// Absent, for one of these causes:
    /// - The driver gives no counts per class, or no `tx_packets` to compare them with.
    /// - Too few frames to know: `tx_packets` is below 1024, after a new association or after its wrap. A later line
    ///   of the same association has the earlier frames too. An association that ends before 1024 frames has no counts.
    /// - The driver sends frames past the per-class count: the sum of the classes was far below `tx_packets`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_class_frames: Option<TxClassCounts>,
    /// Repeated sends per priority class since the association, without the first try. Absent: as
    /// `tx_class_frames`, or the driver does not report acknowledgements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_class_retries: Option<TxClassCounts>,
    /// Frames per priority class that were not delivered, since the association. Absent: as `tx_class_retries`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_class_failed: Option<TxClassCounts>,
    /// Airtime of the frames sent to the access point since the association, in microseconds. Absent: the driver does
    /// not measure it. The kernel then says 0, so 0 is never stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_airtime_us: Option<u64>,
    /// Airtime of the frames received from the access point, in microseconds. Same "absent" as `tx_airtime_us`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_airtime_us: Option<u64>,
    /// Average signal of the acknowledgements from the access point, in dBm. Absent: the driver does not measure it. Some
    /// drivers give one constant value: a reader compares it over time before it uses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ack_signal_avg_dbm: Option<i32>,
    /// Average signal of the beacons alone, in dBm; `signal_avg_dbm` has the data frames too. Absent: the driver does not
    /// give it, or no beacon was measured (the kernel then says 0). It can be constant, as `ack_signal_avg_dbm`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beacon_signal_avg_dbm: Option<i32>,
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
    /// Time that the second half of a wider channel was busy. Absent: the driver does not give it, or did not
    /// give it for this channel; never 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext_busy_ms: Option<u64>,
    /// Time of receiving frames of the own network (`rx_ms` counts the frames of every network). Absent: as `ext_busy_ms`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bss_rx_ms: Option<u64>,
    /// Time that the radio spent in scans, on this channel or on all of them: the driver decides which. Absent: as
    /// `ext_busy_ms`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scan_ms: Option<u64>,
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
    /// Percent of time receiving frames (all, not only ours). Absent: the driver gives no such
    /// counter, so the share is not known. Versions up to 1.1.1 stored an unknown share as 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_pct: Option<f64>,
    /// Percent of time we transmitted. Absent: not known, as `rx_pct`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_pct: Option<f64>,
    pub interval_ms: u64,
    /// Percent of time that the second half of a wider channel was busy. Absent: one of the two surveys has no such
    /// counter, or it started again between them. The other shares do not depend on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext_busy_pct: Option<f64>,
    /// Percent of time receiving frames of the own network. Absent: as `ext_busy_pct`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bss_rx_pct: Option<f64>,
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
    /// Clients that the access point announces in its BSS Load element. Absent when it sends none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bss_load_stations: Option<u16>,
    /// Channel utilisation that the access point announces, as sent: 255 is 100 % busy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bss_load_util_255: Option<u8>,
    /// Whether every key management of the network needs a password. For home mode in this process
    /// only (task 0570): no record, API answer or pack has it.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub password: crate::WifiPassword,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScanReport {
    pub iface: String,
    pub bss: Vec<ScanBss>,
    /// True when results come from a scan we triggered, false when only cached.
    pub fresh: bool,
    /// Why an extra scan ran: `busy_channel`. Absent: a scan of the normal period.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reason: Option<String>,
}

impl ScanReport {
    /// The `reason` of the extra scan of a busy channel (task 0558).
    pub const BUSY_CHANNEL: &'static str = "busy_channel";
}
