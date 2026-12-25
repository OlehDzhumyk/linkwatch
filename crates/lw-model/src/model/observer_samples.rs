//! Records of the measuring host, the router and the LAN (the `host`, `router` and `lan` streams).

use super::*;

/// Health metrics of the measuring host itself (recorded on the `host` stream).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct HostSample {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_used_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_avail_mb: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_free_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temp_c: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpi_throttled: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub throttled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_synced: Option<bool>,
    /// Offset of the system clock from the true time in ms, as chrony gives it. Positive: the clock is ahead.
    /// Absent: not read (no chrony, or no answer), or chrony has no time source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_offset_ms: Option<f64>,
    /// The largest error that the system clock can have in ms, as chrony gives it (always 0 or more). Absent:
    /// as `clock_offset_ms`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_max_error_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub wifi_power_save: BTreeMap<String, bool>,
    /// The host runs on its battery: a Mains supply is off, or a battery discharges. None: unknown
    /// (no `power_supply` directory, a Raspberry Pi, a desktop with no supply entry). Never false for
    /// a missing source (task 0219).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_battery: Option<bool>,
    /// The ACPI platform profile (`low-power`, `balanced`, `performance`). None: the file is not there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_profile: Option<String>,
    /// A VPN or tunnel interface is up (not a monitored one). None: unknown. The same meaning as
    /// `HostCounters::tunnel_up`; `vpn_default_route` is what `HostCounters::vpn_active` means.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tunnel_up: Option<bool>,
    /// The kernel sends internet traffic through such a tunnel. None: unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vpn_default_route: Option<bool>,
}

/// Read-only router telemetry collected via UPnP IGD (optional, disabled by default).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct RouterSample {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_access: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phy_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uptime_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_down_mbps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_up_mbps: Option<f64>,
    /// The mean rate of received data on the WAN side since the last poll with an answer, in Mbit/s. The time
    /// goes from answer to answer, with the sleep of the host in it. The other three rates have the same rule.
    /// Absent: not certain, for one of these causes:
    /// - This poll or the one before has no such total: the first poll, no answer, or an answer without it.
    /// - Another router, or three failed polls in sequence.
    /// - Less than 1 s or more than 300 s between the two answers.
    /// - The host slept during one of the two requests, or an answer took more than a fifth of the time. The
    ///   second one needs a pause between the polls under 12 s; with 5 s it is an answer of more than 1.25 s.
    /// - One of the four totals went back, and it is not certain that this counter only had a 32-bit overflow. A
    ///   total that comes back from 0 takes only its own rate: the 0 took the others already.
    /// - One of the two totals is 0, and one total of this counter was above 0: a router can answer 0 when it
    ///   cannot read the counter. After a real start at 0 the second total above 0 has a rate again; a counter
    ///   that stays 0 has none until it moves. A counter that was never above 0 has the rate 0.
    /// - The total stands at the 32-bit limit, or it grew faster than 10 Gbit/s (2 million packets per second).
    ///
    /// Three assumptions; without them the rate can be wrong: the router reads its counters during the request
    /// (one that caches them has a larger error than 20 %), a reset clears all four totals, and a 32-bit counter
    /// starts again at 2^32.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_rx_mbps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_tx_mbps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_rx_pps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_tx_pps: Option<f64>,
    /// True when the router's cumulative byte counter is clamped at i32/u32 MAX.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub bytes_saturated: bool,
    /// The counter of received bytes on the WAN side as the router gave it: a running total since a time that
    /// the router does not say. Many routers count to 2^32 and start again. 0 can also be the answer of a
    /// router that could not read the counter. Absent: the router did not give it. The volume of a home: not
    /// for guests and not for the evidence bundle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_rx_bytes: Option<u64>,
    /// As `wan_rx_bytes`, for sent bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_tx_bytes: Option<u64>,
    /// The counter of received packets on the WAN side as the router gave it: a running total, as
    /// `wan_rx_bytes`. It can decide `counter_reset` too. Absent: the router did not give it, or a version
    /// before task 0824 wrote the line. Not for guests and not for the evidence bundle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_rx_pkts: Option<u64>,
    /// As `wan_rx_pkts`, for sent packets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_tx_pkts: Option<u64>,
    /// The router set its counters back since the last poll with an answer: true, a total went back and it is
    /// not a 32-bit overflow; false, a total went on that no line reaches from 0 since that poll. Absent: not
    /// compared (first poll, no totals), or not certain, which is usual while the totals are small. A router
    /// that gives only 32-bit byte totals gets no mark (one that leaves the 32-bit limit is the exception): the
    /// raw totals are above. A total of 0 gives no mark, because the read can have failed in the router: the next
    /// total above 0 is compared with the one before the 0. The mark of a real reset comes in that poll, if a
    /// 32-bit overflow is not possible in the time between the two; if it is, the mark never comes (200,000,000
    /// old packets: after 34 minutes).
    /// Assumptions: a reset clears all four totals, and a 32-bit counter starts again at 2^32.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counter_reset: Option<bool>,
}

impl RouterSample {
    /// True when the router reports that the WAN is not up.
    ///
    /// UPnP IGD values (compared case-insensitively):
    /// - `ConnectionStatus` (WANIPConnection): Unconfigured, Connecting, Connected,
    ///   PendingDisconnect, Disconnecting, Disconnected. Only `Connected` is up.
    /// - `PhysicalLinkStatus` (WANCommonInterfaceConfig): Up, Down, Initializing, Unavailable. Only `Up` is up.
    ///
    /// A missing value is not "down": routers that do not report it stay silent.
    pub fn wan_down(&self) -> bool {
        self.wan_status.as_deref().is_some_and(|s| !s.eq_ignore_ascii_case("Connected"))
            || self.phy_status.as_deref().is_some_and(|s| !s.eq_ignore_ascii_case("Up"))
    }
}

/// Active device count on the local subnet (counts only; no addresses or MACs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LanSample {
    pub iface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix_len: Option<u8>,
    pub probed: u32,
    pub ping_alive: u32,
    pub arp_alive: u32,
    pub unique_seen: u32,
}
