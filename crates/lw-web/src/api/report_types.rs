//! Body of `GET /api/report`: the structured report that the UI shows. `cargo test` writes its
//! TypeScript declarations to `src/web/ui/src/api/`.

use crate::model::{IfaceRole, IncidentOrigin, Msg, PathState, Verdict};
use crate::verdict::Headline;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ReportHour {
    pub hour: u32,
    pub ticks: u64,
    pub loss_pct: f64,
    pub gw_rtt_med: Option<f64>,
    pub net_rtt_med: Option<f64>,
    pub net_rtt_p95: Option<f64>,
    pub episodes: u32,
    pub micro_drops: u32,
}

#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ReportIface {
    pub iface: String,
    pub role: Option<IfaceRole>,
    pub ticks: u64,
    pub availability_pct: f64,
    pub episodes: u32,
    pub micro_drops: u32,
    pub down_s: f64,
    pub longest_s: f64,
    pub gw_rtt_med: Option<f64>,
    pub net_rtt_med: Option<f64>,
    pub loaded_gw_rtt_med: Option<f64>,
    pub loaded_net_rtt_med: Option<f64>,
    pub peak_net_rtt_p95: Option<f64>,
    pub signal_med: Option<f64>,
    pub busy_med: Option<f64>,
    pub retry_rate_per_min: Option<f64>,
    pub stalls: u32,
    pub roams: u32,
    pub speed_med_mbps: Option<f64>,
    pub hours: Vec<ReportHour>,
    /// The measured and the not-measured time of the path (task 0470): availability counts only
    /// the measured time.
    pub coverage: crate::analyze::Coverage,
    /// The measured share (whole percent, rounded down) when the path did not measure at least
    /// `COVERAGE_NOTE_MIN_S` (`Coverage::needs_note`): the UI shows it next to the availability.
    pub coverage_note_pct: Option<u64>,
    /// The end of the newest network-caused episode of this path in the whole report, also one
    /// not in the cut list of 100 (review 0510 f1): the Now view does not count an open run that
    /// starts at or before it again. None when the path has no network-caused episode.
    pub network_last_end: Option<DateTime<Utc>>,
}

#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ReportEpisode {
    pub iface: String,
    pub role: IfaceRole,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub duration_s: f64,
    pub state: PathState,
    /// The first bad state of the episode (differs from `state` when the failure moved).
    pub onset_state: PathState,
    pub cause: Verdict,
    pub origin: IncidentOrigin,
    pub band: Option<String>,
    pub speedtest_active: bool,
    /// Context lines (translatable; `text` is English).
    pub context: Vec<Msg>,
    /// The detective's graded attribution with its evidence.
    pub finding: crate::analyze::attribution::Finding,
    /// The core rule "counts as network-caused" (`Episode::is_network_caused`).
    pub network_caused: bool,
    /// A layer that one path named alone: the router itself is not excluded (ADR 0010;
    /// `Episode::is_one_path_layer`, task 0261).
    pub one_path_layer: bool,
    /// A short outage during the monitor's own speed test (`analyze::is_load_provoked`).
    pub load_provoked: bool,
}

#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ReportRouter {
    pub samples: u64,
    pub model: Option<String>,
    pub uptime_resets: u32,
    pub wan_down_samples: u64,
    pub wan_rx_mbps_med: Option<f64>,
    pub wan_rx_mbps_p95: Option<f64>,
}

#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ReportLan {
    pub samples: u64,
    pub arp_alive_med: Option<f64>,
    pub arp_alive_max: Option<u32>,
    pub unique_seen_max: Option<u32>,
}

/// `GET /api/report`: structured analyzer summary + grouped incidents for the running or saved session.
#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct ReportResponse {
    pub session: String,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub hours: f64,
    pub verdict: Option<Verdict>,
    /// English sentence; `verdict_code` + `verdict_args` let the UI translate it
    /// (`report.vc.<code>`).
    pub verdict_summary: String,
    pub verdict_code: String,
    pub verdict_args: BTreeMap<String, String>,
    pub network_incidents: u32,
    pub load_incidents: u32,
    pub observer_incidents: u32,
    /// Incidents that the analyzer could not attribute (never counted as network faults).
    pub inconclusive_incidents: u32,
    pub ifaces: Vec<ReportIface>,
    /// The newest episodes, newest first: at most `MAX_REPORT_EPISODES` (`api/report.rs`).
    pub episodes: Vec<ReportEpisode>,
    /// All episodes of the report (task 0507). More than `episodes.len()` when the list is cut:
    /// the UI then says "100 of 124".
    pub episodes_total: usize,
    /// The network-caused episodes of the whole report (`Episode::is_network_caused`, task 0510),
    /// also those not in the cut list: the Now badge counts them. Not `network_incidents`: that
    /// counts incidents (overlapping episodes of different paths).
    pub network_episodes_total: usize,
    /// Analyzer findings, patterns and observer notes as translatable messages.
    pub findings: Vec<Msg>,
    pub patterns: Vec<Msg>,
    pub observer_findings: Vec<Msg>,
    /// Observer Trust Score of the session (`clean | caution | polluted` + reasons).
    pub observer_trust: crate::analyze::ObserverTrust,
    /// The canary health mark of the session (task 0435): `healthy`, `not_healthy` with a reason,
    /// or `unknown`. A `not_healthy` mark means no surface blames the network for this session.
    pub canary: super::canary_mark::CanaryMark,
    /// Conditions that blind one element for the whole session (reported once).
    pub session_blinds: Vec<crate::analyze::SessionBlind>,
    pub router: Option<ReportRouter>,
    pub lan: Option<ReportLan>,
    /// The start of the kept data when older data of the session is not in the report
    /// (ADR 0013 D4): deleted, or outside the analysis window.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub kept_from: Option<DateTime<Utc>>,
    /// The marks "bad now" of the session and what linkwatch saw at each (task 0428). Never the
    /// note: the cache serves every reader; the owner reads notes from `GET /api/marks`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Vec<crate::session::evidence::marks::MarkRow>>,
}

impl ReportResponse {
    /// Puts the headline `h` on the report: the verdict and its sentence, code and arguments.
    pub(super) fn set_headline(&mut self, h: Headline) {
        self.verdict = h.verdict;
        self.verdict_summary = h.text;
        self.verdict_code = h.code.into();
        self.verdict_args = h.args;
    }
}
