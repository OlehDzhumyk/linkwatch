//! Shared record types: the on-disk contract (JSON Lines) and the in-memory contract between
//! modules. A change follows the session format rule (docs/CONTRACTS.md, `stored_line`).

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, net::Ipv4Addr};
pub const SCHEMA_VERSION: u32 = 1;
/// Wi-Fi frequency band label for a centre frequency in MHz.
pub fn wifi_band(freq_mhz: u32) -> &'static str {
    match freq_mhz {
        2400..=2500 => "2.4 GHz",
        4900..=5924 => "5 GHz",
        5925..=7200 => "6 GHz",
        _ => "other",
    }
}
/// Whether an outage episode was caused by the network or by the measuring device itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IncidentOrigin {
    Network,
    Observer,
    #[default]
    Unknown,
}

/// Role of a monitored interface. Free-form name lives in `IfaceId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IfaceRole {
    Wifi,
    Ethernet,
    Other,
}

/// Aggregate over several internet targets probed in the same second.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct MultiResult {
    pub ok: u8,
    pub of: u8,
    /// Median RTT of the successful probes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtt_ms: Option<f64>,
    /// How much less `rtt_ms` is without the host part of each probe (`ProbeResult.host_ms`, task
    /// 0641). Absent: not measured for each successful probe, never "0 ms".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_ms: Option<f64>,
}

/// Layer-1/3 state of an interface, read from the kernel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LinkState {
    /// Interface exists in the kernel.
    pub present: bool,
    /// IFF_UP, and operstate "up" (or "unknown", from a driver that does not set it, with carrier).
    pub up: bool,
    /// Carrier (cable plugged / Wi-Fi associated).
    pub carrier: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipv4: Option<Ipv4Addr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefix_len: Option<u8>,
    /// Default gateway reachable through this interface, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gateway: Option<Ipv4Addr>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    /// IPv6 address, DAD failure and IPv6 gateway (ADR 0012, task 0462); flattened.
    #[serde(flatten)]
    pub v6: Link6,
}

/// Classified state of one interface path at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PathState {
    /// Everything answers within thresholds.
    Ok,
    /// Answers, but loss or latency above thresholds.
    Degraded,
    /// Interface missing, down, or no carrier / not associated.
    LinkDown,
    /// Link up but no IPv4 address or no gateway.
    NoIp,
    /// Gateway (router) does not answer.
    LanDown,
    /// Router answers, ISP first hop does not.
    IspDown,
    /// ISP hop answers (or unknown), no internet target answers.
    WanDown,
    /// Internet answers, DNS does not.
    DnsDown,
    /// Not enough data yet (startup).
    Unknown,
}

impl PathState {
    /// Name as written in JSON (snake_case), without serialising.
    pub fn as_str(self) -> &'static str {
        match self {
            PathState::Ok => "ok",
            PathState::Degraded => "degraded",
            PathState::LinkDown => "link_down",
            PathState::NoIp => "no_ip",
            PathState::LanDown => "lan_down",
            PathState::IspDown => "isp_down",
            PathState::WanDown => "wan_down",
            PathState::DnsDown => "dns_down",
            PathState::Unknown => "unknown",
        }
    }
}

/// Cross-interface verdict for one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    AllOk,
    /// Problem only on the Wi-Fi path, wired path fine.
    WifiProblem,
    /// Problem only on a wired path.
    WiredProblem,
    /// All paths fail at the router.
    RouterProblem,
    /// All paths fail beyond the router, and the ISP hop is seen down (cable line / ISP).
    LineProblem,
    /// All paths fail beyond the ISP hop.
    InternetProblem,
    /// All paths fail beyond the router, but the ISP hop was never seen, so the line and the
    /// internet cannot be told apart (ADR 0009).
    UpstreamProblem,
    /// All paths fail beyond the first link, and none of them proves that the router answered through
    /// the outage: the router and the connection behind it cannot be told apart (ADR 0027). On disk it
    /// is `mixed` with a mark (`verdict_stored`).
    RouterOrBeyond,
    Dns,
    /// Paths fail at different layers at the same time (for example Wi-Fi cannot reach the
    /// router while the cable reaches it but not the internet), so no single layer explains
    /// them.
    Mixed,
    /// Only one path monitored, cannot compare.
    SinglePath,
    /// No verdict yet. Also a stored name that a later linkwatch wrote.
    #[serde(other)]
    Unknown,
}

/// One line per interface per probe tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct Sample {
    pub iface: String,
    pub role: IfaceRole,
    /// `None` (`null` in the line): nobody read the link in this tick. That is not "no link": what
    /// it means is the rule of each reader. A line without the key is no sample (`required`).
    #[serde(deserialize_with = "required")]
    #[cfg_attr(feature = "ts", ts(optional = false))]
    pub link: Option<LinkState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gw: Option<probe::ProbeResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isp: Option<probe::ProbeResult>,
    pub net: MultiResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tcp: Option<MultiResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dns: Option<probe::ProbeResult>,
    /// The class of the DNS server of `dns` (task 0224). Sessions before it have none: one class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns_class: Option<crate::DnsClass>,
    /// What the DNS query of `dns` got back (task 0224). None: no reply parsed (a local socket
    /// error) or a session before task 0224.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns_answer: Option<crate::DnsAnswer>,
    /// The host uses the server of `dns` for its own names (task 0224 r2): the lease or the
    /// upstream `resolv.conf` names it (a provider server, or a router named by the lease). Only
    /// such a query can make `dns_down`; a public server or a gateway that the lease does not name
    /// is for comparison. None: a session before it (an unclassed query counts, as before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns_used: Option<bool>,
    /// Bytes since previous sample (passive load indicator). `None` (`null`): not read, never 0.
    #[serde(deserialize_with = "required")]
    #[cfg_attr(feature = "ts", ts(optional = false))]
    pub rx_delta: Option<u64>,
    #[serde(deserialize_with = "required")]
    #[cfg_attr(feature = "ts", ts(optional = false))]
    pub tx_delta: Option<u64>,
    pub state: PathState,
    /// A speed test loaded this interface during this tick (task 0354). Sessions recorded
    /// before task 0354 set it on every interface while a test ran on any of them.
    pub speedtest_active: bool,
    /// Host late: started or probed over 1.5 periods, or an RTT over the probe timeout (older: late start only). See CONTRACTS `lw-run`.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub overrun: bool,
    /// A Wi-Fi scan (off-channel) ran on this interface in this tick: ours, or (task 0220) another program's.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub scan_active: bool,
    /// Task 0220 (H6): `Some(true)` another program scanned this Wi-Fi interface in this tick;
    /// `Some(false)` none or only ours; `None` unknown (no listener, cable, older session).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scan_external: Option<bool>,
    /// Wall-clock time of the tick start (when the probes were sent). The envelope `ts` is the
    /// time the record was written, which is later by up to the probe timeout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<chrono::DateTime<chrono::Utc>>,
    /// Operating Wi-Fi frequency (MHz) during this tick, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freq_mhz: Option<u32>,
    /// Packets (rx + tx) since the previous sample: many small packets load Wi-Fi airtime even
    /// at a low byte rate (torrent/DHT, sync clients).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pkt_delta: Option<u64>,
    /// The IPv6 results of this tick (ADR 0012, task 0462); flattened, collect only.
    #[serde(flatten)]
    pub v6: Sample6,
}

/// Reads a value or `null` from a key that must be there: without this, serde reads a missing key of
/// an `Option` as `None`, and a damaged line would load as "not read".
fn required<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::deserialize(d)
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Everything written to disk is a Record inside an Envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Record {
    Sample(Sample),
    Event(EventKind),
    Wifi(WifiStation),
    Survey {
        iface: String,
        entries: Vec<SurveyEntry>,
    },
    ChannelLoad(ChannelLoad),
    Scan(ScanReport),
    Speed(SpeedResult),
    Heartbeat {
        uptime_s: f64,
    },
    Host(HostSample),
    Router(RouterSample),
    Lan(LanSample),
    /// Link and host counters of the run (task 0422), on the `host` stream.
    Counters(RunCounters),
    /// A record type written by a newer version (forward compatibility; never written).
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stream {
    Samples,
    Events,
    Wifi,
    Speed,
    Host,
}

impl Stream {
    pub const ALL: [Stream; 5] = [Stream::Samples, Stream::Events, Stream::Wifi, Stream::Speed, Stream::Host];
    pub fn name(self) -> &'static str {
        match self {
            Stream::Samples => "samples",
            Stream::Events => "events",
            Stream::Wifi => "wifi",
            Stream::Speed => "speed",
            Stream::Host => "host",
        }
    }
}

/// On-disk line. `seq` is assigned by the writer and is gap-free per data dir
/// across restarts; a gap in seq means lost records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Envelope {
    pub v: u32,
    pub run: String,
    pub seq: u64,
    /// UTC, RFC 3339 with milliseconds.
    pub ts: chrono::DateTime<chrono::Utc>,
    /// CLOCK_MONOTONIC nanoseconds at creation (for ordering/intervals within a boot).
    pub mono_ns: u64,
    #[serde(flatten)]
    pub rec: Record,
}

mod event;
mod event_kind;
mod host_alert;
mod no_rate; // task 0833
mod observer_samples;
pub(crate) mod probe;
pub(crate) mod readiness;
pub use event_kind::EventKind;
pub use host_alert::{HostAlertCause, HostAlertKind, host_alert_iface};
pub use no_rate::{NoRateCause, NoRates};
pub use observer_samples::{HostSample, LanSample, RouterSample};
mod path_state;
mod record;
#[cfg(test)]
mod tests;
mod verdict;
pub mod verdict_stored;
mod wifi;
pub use wifi::{ChannelLoad, ScanBss, ScanReport, SurveyEntry, WifiStation};
mod lease;
mod rtnl_event;
mod run_counters;
mod session_meta;
mod tx_watchdog;
pub use lease::{DhcpLeaseEvent, HostRole, LeaseField, LeaseHost, LeaseInfo, LeaseNotSeen, LeaseSource};
pub use session_meta::SessionMeta;
mod sentinels;
mod target;
pub use sentinels::{PcieErrors, PowerSupply, RfkillRadio, UeventAction, UeventEvent, UeventSubsystem};
pub use target::{NetworkChange, NetworkFingerprint, PathTarget, TargetMatch, TargetStep};
mod evidence;
pub(crate) mod ipv6_fields;
pub(crate) mod ipv6_mode;
pub use ipv6_fields::{Dns6Class, Link6, Sample6};
pub(crate) mod log_fact;
pub use evidence::*;
pub use rtnl_event::{IpFamily, RtnlChange, RtnlEvent};
pub use run_counters::{HostCounters, LinkCounters, RunCounters};
pub use tx_watchdog::{TxWatchdog, WatchdogMeaning, WatchdogWhy};
mod radio_notice; // task 0649
pub use radio_notice::{RadioNotice, RadioNoticeEvent, RadioNoticeSupport, radio_notice_support};
mod radio_facts; // task 0685
pub use radio_facts::TxClassCounts;
mod transport_counters; // task 0683
pub use transport_counters::{
    CongestionControl, IcmpCounters, IgmpLevel, IgmpQuerier, IpCounters, LinkPackets, PacketCounters, SocketLevels, TcpCounters,
    TcpExtCounters, TcpSettings, UdpCounters,
};
mod cpu_counters; // task 0684
pub use cpu_counters::{CpuCounters, CpuGovernor, LinkInterrupts, OwnCounters, SystemLevels};
mod reader_state; // task 0667
pub use reader_state::{ReaderName, ReaderState, ReaderStateEvent, ReaderWhy, reader_state_at_end};
mod probe_detail; // task 0668
pub use probe_detail::{EchoKind, LateReply, ProbeRefusal, RefusedBy, ReplyTtl};
mod router_facts; // task 0687
pub use router_facts::{NoFactCause, NoFacts, RouterConnection, RouterFactsEvent};
mod speed;
pub use speed::{SpeedResult, SpeedTcp};
pub mod mark; // task 0428
pub use mark::{Mark, MarkRefusal, MarkRequest, MarkSource, check_mark_input, mark_id, mark_limits};
