//! `linkwatch analyze`: compress a session into a short, explainable report.
//!
//! Deterministic rules only, every finding states its evidence:
//! - outage episodes per interface (bad ticks merged when gaps are short) and their cross-path cause,
//! - micro-drops (1–2 s) counted separately: these are what people feel as "it froze for a moment",
//! - hourly profile (local time): loss, RTT median/p95, episodes,
//! - anomalous minutes by robust z-score (median/MAD) on RTT, signal and channel busy,
//! - regularity of episodes (fixed period, same time of day),
//! - context around each episode: roam, channel change, link change, low signal, busy channel,
//!   speed test, router (DOCSIS) log lines when imported.
//!
//! Streaming over samples: the analyzer does not keep `Sample` records, but its memory still grows
//! with the session. Per interface it keeps one value per tick for the RTT, the hourly rows and
//! the speed statistics (`accs::RttAcc`: `hour_gw`, `hour_net`, `loaded_*`), plus per-minute
//! buckets, signal and busy-channel readings, events, episodes and router and LAN samples
//! (`ingest::Ingested`). The cost is linear in the session length. The live report
//! rebuilds this state from the session files and the web cache reuses the result for
//! `REPORT_FRESH` (docs/ARCHITECTURE.md, P7; the checkpoint is step R9).

mod accs;
pub mod attribution;
#[cfg(test)]
mod attribution_tests;
pub mod availability;
mod coverage;
mod detect;
mod engine;
mod export;
pub mod hop;
mod ingest;
pub mod limits;
mod markdown;
mod minutes;
mod opts;
pub mod reclassify;
mod session_result;
mod stages;
#[cfg(test)]
mod tests;
mod tz;

use crate::classify::median;
use crate::model::*;
use chrono::{DateTime, Duration, FixedOffset, TimeZone, Timelike, Utc};
pub use coverage::{Coverage, coverage_limits, coverage_msg};
pub use engine::Analyzer;
pub use export::{ReportWithHeadline, analysis_text, with_headline};
pub(crate) use markdown::snake;
pub use markdown::to_markdown;
pub use opts::Opts;
use serde::{Deserialize, Serialize};
pub use session_result::SessionResult;
pub(crate) use stages::incidents::network_incidents;
pub use stages::incidents::{IncidentKind, IncidentSpan, incident_spans};
/// The code of the blind of an episode that is bad at the start of the kept data (ADR 0013 D4;
/// the session loader gives it, the daily summaries read it).
pub const BLIND_DATA_KEPT_FROM: &str = "b_data_kept_from";
pub use stages::windows::router_log_near;
/// The near window of a host alert, for the canary health rule (`verdict::canary_health`): one definition.
pub use stages::windows::{HOST_NEAR_AFTER_S, HOST_NEAR_BEFORE_S};
use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;
pub(crate) use tz::utc;
pub use tz::{session_tz, zone_label};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Episode {
    pub iface: String,
    pub role: IfaceRole,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub duration_s: f64,
    pub ticks: u32,
    /// The state that names the episode: the failure nearest to the user among the bad states
    /// with a real share of the ticks (see `stages::episodes::dominant_state`).
    pub state: PathState,
    /// The first bad state of the episode. It differs from `state` when the failure moved, for
    /// example a path that started as `WanDown` and ended as `LanDown`.
    pub onset_state: PathState,
    /// The layer verdict of the episode: what the other paths did at the same time (stage
    /// `cross_path`). `SinglePath` when no other path could be compared.
    pub cause: Verdict,
    #[serde(default)]
    pub origin: IncidentOrigin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<String>,
    #[serde(default)]
    pub speedtest_active: bool,
    pub context: Vec<String>,
    /// `context` as translatable messages (same order).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub context_msg: Vec<Msg>,
    /// The detective's graded attribution with its evidence (docs/INCIDENT-ATTRIBUTION.md).
    pub finding: attribution::Finding,
    /// No other path took part during the episode (stage `cross_path`): its cause comes from this
    /// path alone, so a layer in it does not exclude the router (ADR 0010). The one rule of "one
    /// path" for the headline and the support pack; the configured interfaces do not count.
    #[serde(skip)]
    pub one_path: bool,
}

/// The one sort key of episodes, attributed or not: start, then interface name, then end.
fn time_key(start: DateTime<Utc>, iface: &str, end: DateTime<Utc>) -> (DateTime<Utc>, &str, DateTime<Utc>) {
    (start, iface, end)
}

impl Episode {
    /// The one time order of episodes, used by every list of them: by start, then by interface
    /// name, then by end. Two paths that fail in the same second give the same list (and the
    /// same incidents and evidence) whatever order their samples arrived in.
    pub fn time_order(&self, other: &Episode) -> std::cmp::Ordering {
        time_key(self.start, &self.iface, self.end).cmp(&time_key(other.start, &other.iface, other.end))
    }

    /// Adds one context line (English text and message).
    pub fn note(&mut self, m: Msg) {
        self.context.push(m.text.clone());
        self.context_msg.push(m);
    }

    /// The one rule "counts as network-caused", shared by every surface: the headline layer,
    /// the incident counts, the findings, the Markdown report and the support pack.
    ///
    /// An episode counts when all of these hold:
    /// - its origin is not `Observer` (the host explains it);
    /// - it is not load-provoked (a short outage during the monitor's own speed test);
    /// - its attribution is `Network`, `NetworkDespiteHost` or host plus network. `ObserverLikely`,
    ///   `ObserverConfirmed` and `Inconclusive` do not count; see [`Episode::is_inconclusive`] for
    ///   the last one.
    pub fn is_network_caused(&self) -> bool {
        self.origin != IncidentOrigin::Observer && !is_load_provoked(self) && self.finding.attribution.is_network_caused()
    }

    /// The one rule "a layer that one path named alone" (ADR 0010): no other path took part
    /// ([`Episode::one_path`]), the episode is network-caused, and its cause is a layer that one
    /// path can prove (`Verdict::provable_by_one_path`). The router itself is not excluded, so
    /// every surface that shows such an episode says so.
    pub fn is_one_path_layer(&self) -> bool {
        self.one_path && self.is_network_caused() && self.cause.provable_by_one_path()
    }

    /// A layer beyond the router that one path named alone ([`Episode::is_one_path_layer`]):
    /// not `Dns`, which proves that the radio carried traffic. A concurrent session can correct
    /// it, and it did not hit "every path".
    pub fn is_one_path_beyond_router(&self) -> bool {
        self.is_one_path_layer() && self.cause.is_beyond_router()
    }

    /// The analyzer could not judge the network element that the layer verdict blames
    /// (attribution `Inconclusive`), and the episode is neither an observer nor a load episode.
    /// Such an episode is counted on its own. It is never a network fault and never an ISP fault.
    pub fn is_inconclusive(&self) -> bool {
        self.origin != IncidentOrigin::Observer
            && !is_load_provoked(self)
            && self.finding.attribution == attribution::Attribution::Inconclusive
    }
}

/// True when a non-observer episode occurred during the monitor's own speed test and was short
/// enough (<= [`limits::LOAD_EPISODE_MAX_S`]) to represent self-induced saturation rather than an
/// idle unprovoked outage.
pub fn is_load_provoked(ep: &Episode) -> bool {
    ep.origin != IncidentOrigin::Observer && ep.speedtest_active && ep.duration_s <= limits::LOAD_EPISODE_MAX_S
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct BandStats {
    pub band: String,
    pub ticks: u64,
    pub bad_ticks: u64,
    pub availability_pct: f64,
    pub episodes: u32,
    pub micro_drops: u32,
    pub gw_rtt_med: Option<f64>,
    pub net_rtt_med: Option<f64>,
    pub signal_med: Option<f64>,
    pub channels: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct HourRow {
    pub hour: u32,
    pub ticks: u64,
    pub loss_pct: f64,
    pub gw_rtt_med: Option<f64>,
    pub gw_rtt_p95: Option<f64>,
    pub net_rtt_med: Option<f64>,
    pub net_rtt_p95: Option<f64>,
    pub episodes: u32,
    pub micro_drops: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Anomaly {
    pub iface: String,
    pub metric: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub peak: f64,
    pub baseline: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct IfaceReport {
    pub iface: String,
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

impl IfaceReport {
    /// The one "path measured" rule (tasks 0403, 0505): the interface has a tick with probes. A
    /// path without one is no path of the headline, the coverage limits or the comparison.
    pub fn measured(&self) -> bool {
        self.ticks > 0
    }

    /// A configured interface that never measured and never had link: not connected at all
    /// (`f_never_link`), as opposed to link without an address (`f_no_addr`).
    pub fn never_had_link(&self) -> bool {
        !self.measured() && !self.had_link
    }
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct RouterReport {
    pub samples: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_down_mbps: Option<f64>,
    pub uptime_resets: u32,
    pub wan_down_samples: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_rx_mbps_med: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_rx_mbps_p95: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_rx_pps_med: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_rx_pps_p95: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_tx_pps_med: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan_tx_pps_p95: Option<f64>,
    #[serde(default)]
    pub bytes_saturated: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct LanReport {
    pub samples: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arp_alive_med: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arp_alive_max: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ping_alive_med: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_seen_max: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_arp_alive_med: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offpeak_arp_alive_med: Option<f64>,
}

/// How far the measuring host itself can be trusted for this session
/// (docs/HOST-ISOLATION-SCENARIOS.md section 3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TrustLevel {
    /// No host problem seen: every verdict is about the network.
    #[default]
    Clean,
    /// Short host effects; the incidents they touched are excluded, the rest is valid.
    Caution,
    /// The host distorted the measurement for a large part of the run.
    Polluted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ObserverTrust {
    pub level: TrustLevel,
    /// Why the level is not `clean` (most serious first).
    pub reasons: Vec<Msg>,
}

/// The DNS queries that one server got and answered, over all paths (stage `ingest`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DnsServerCount {
    pub queries: u64,
    pub answers: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Report {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub hours: f64,
    pub ifaces: Vec<IfaceReport>,
    pub episodes: Vec<Episode>,
    pub causes: BTreeMap<String, u32>,
    pub anomalies: Vec<Anomaly>,
    pub patterns: Vec<String>,
    pub monitor_gaps: Vec<String>,
    pub router_log_matches: Vec<String>,
    pub findings: Vec<String>,
    /// `findings` and `patterns` as translatable messages (same order).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings_msg: Vec<Msg>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patterns_msg: Vec<Msg>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observer_findings_msg: Vec<Msg>,
    /// Network-caused incidents merged across interfaces, by layer cause. Only incidents that
    /// count by [`Episode::is_network_caused`]: observer, load-provoked and inconclusive
    /// incidents are not here.
    pub incidents: BTreeMap<String, u32>,
    /// Probe interval of the session in seconds (time resolution of the report).
    pub tick_s: f64,
    pub micro_max_s: f64,
    #[serde(default)]
    pub observer_incidents: u32,
    #[serde(default)]
    pub network_incidents: u32,
    #[serde(default)]
    pub load_incidents: u32,
    /// Incidents that the analyzer could not attribute (attribution `Inconclusive`, no network
    /// episode in the incident). Not network incidents and not observer incidents.
    #[serde(default)]
    pub inconclusive_incidents: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub security_events: Vec<String>,
    /// The time of the last DHCP server change among the security events (stage `context`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_dhcp_server_change: Option<DateTime<Utc>>,
    /// The start of the outage that is open at the end of the data: the earliest start of the
    /// open outage of a path, where an outage ends only at a tick with link that is not bad
    /// (`OpenEp::open_outage_start`), so it survives restarts, stops and host freezes. Not in
    /// the JSON: it describes the end of the data, which only the live headline reads
    /// (`verdict::dhcp_age`), and a finished report must not change.
    #[serde(skip)]
    pub outage_start: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observer_findings: Vec<String>,
    #[serde(default)]
    pub observer_trust: ObserverTrust,
    /// Conditions that blind one element for the whole session (section 10), reported once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub session_blinds: Vec<SessionBlind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub router: Option<RouterReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lan: Option<LanReport>,
    /// Queries and answers per DNS server, for the finding that names a dead one (task 0370).
    /// Not in the JSON: only `detect::findings` reads it.
    #[serde(skip)]
    pub dns_servers: BTreeMap<Ipv4Addr, DnsServerCount>,
    /// UTC offset of the session in seconds ([`Opts::tz`]); the Markdown report shows times in it.
    #[serde(skip)]
    pub tz_offset_s: i32,
    /// The start of the kept data when older data of the session was deleted or is outside the
    /// analysis window (ADR 0013 D4); `None` when nothing was cut. Set by the session loader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_from: Option<DateTime<Utc>>,
    /// The worst readiness level of the runs of the report, for its canary health mark. `None`:
    /// not recorded, the mark is unknown. No analysis stage fills it: the session loader does
    /// (`lw-session` `acc.rs`, `readiness::Runs::over`, task 0461).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readiness: Option<StartReadiness>,
}

impl Report {
    /// The session's time zone as a fixed offset (UTC when unknown).
    pub fn tz(&self) -> FixedOffset {
        FixedOffset::east_opt(self.tz_offset_s).unwrap_or_else(utc)
    }
}

/// A condition that hides one element for the whole session (docs/INCIDENT-ATTRIBUTION.md, section 10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionBlind {
    pub element: attribution::Element,
    pub by: attribution::BlindCause,
    /// How much of the session the condition covers, in percent (0 when a share does not apply).
    pub share_pct: f64,
    pub msg: Msg,
}

/// One router log line (DOCSIS event log), already converted to UTC.
#[derive(Debug, Clone)]
pub struct RouterLine {
    pub ts: DateTime<Utc>,
    pub priority: String,
    pub text: String,
}

/// Parse a cable-modem DOCSIS event log (copied from the router web UI): lines containing
/// "MM/DD/YYYY HH:MM:SS", tab or space separated priority and text. Router time is local time
/// at the offset `tz` (the session's, [`session_tz`]).
pub fn parse_router_log(text: &str, tz: FixedOffset) -> Vec<RouterLine> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(pos) = find_date(line) else { continue };
        let dt_s = &line[pos..pos + 19];
        let Ok(naive) = chrono::NaiveDateTime::parse_from_str(dt_s, "%m/%d/%Y %H:%M:%S") else { continue };
        let Some(local) = tz.from_local_datetime(&naive).single() else { continue };
        let rest = line[pos + 19..].trim();
        let prio = ["Critical", "Error", "Warning", "Notice", "Information"]
            .iter()
            .find(|p| rest.contains(*p))
            .map(|s| s.to_string())
            .unwrap_or_default();
        // Text follows the priority word when present ("<type> <priority> <text>;CM-MAC=...").
        let after = rest.find(prio.as_str()).filter(|_| !prio.is_empty()).map_or(rest, |i| &rest[i + prio.len()..]);
        let text = after.split(';').next().unwrap_or(after).trim().to_string();
        out.push(RouterLine { ts: local.with_timezone(&Utc), priority: prio, text });
    }
    out
}

fn find_date(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    if b.len() < 19 {
        return None;
    }
    (0..=b.len() - 19).find(|&i| {
        let s = &b[i..i + 19];
        s[2] == b'/'
            && s[5] == b'/'
            && s[10] == b' '
            && s[13] == b':'
            && s[16] == b':'
            && [0, 1, 3, 4, 6, 7, 8, 9, 11, 12, 14, 15, 17, 18].iter().all(|&k| s[k].is_ascii_digit())
    })
}
