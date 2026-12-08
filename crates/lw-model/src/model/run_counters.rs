//! The link and host counters of one read during the run (task 0422).
//!
//! A counter is the change since the read before. `None` is unknown (first read, source not read,
//! counter went down), never 0.

use super::*;

/// One read of the counters, as it is stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct RunCounters {
    /// Seconds that the changes cover. None: the first read of the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secs: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub links: Vec<LinkCounters>,
    #[serde(default)]
    pub host: HostCounters,
    /// The sources that this read did not see: no file, no permission, not Linux. `<source>` for
    /// the host, `<iface>:<source>` for a path. Not seen is unknown, never good.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub not_seen: Vec<String>,
}

/// The counters of one monitored interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LinkCounters {
    pub iface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrier_changes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_errors: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_errors: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_dropped: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_dropped: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_crc_errors: Option<u64>,
    /// Negotiated link speed now (not a change). Wi-Fi and a port without carrier give none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_mbps: Option<u32>,
    /// Duplex now, as the kernel names it (`full`, `half`, `unknown`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplex: Option<String>,
}

/// The counters of the measuring host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct HostCounters {
    /// ICMP messages that arrived damaged (`Icmp: InErrors`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_in_errors: Option<u64>,
    /// TCP segments sent again (`Tcp: RetransSegs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_retrans: Option<u64>,
    /// UDP datagrams dropped for a full socket buffer (`Udp: RcvbufErrors`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp_rcvbuf_errors: Option<u64>,
    /// Packets that the receive backlog of a CPU dropped (`softnet_stat`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub softnet_dropped: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oom_kills: Option<u64>,
    /// Pages swapped in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_in: Option<u64>,
    /// Pages swapped out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_out: Option<u64>,
    /// Microseconds in which some task waited for a CPU (PSI `some total`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_stall_us: Option<u64>,
    /// Microseconds in which some task waited for IO.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub io_stall_us: Option<u64>,
    /// Microseconds in which some task waited for memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_stall_us: Option<u64>,
}
