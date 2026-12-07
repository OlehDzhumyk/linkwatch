//! The public types of the support pack: options, input and the pack itself. Data only; the
//! rules that fill them are in the crate root.

use super::SupportPointRow;
use crate::analyze::RouterLine;
use crate::router::{CveLookupResponse, RouterAudit};
use crate::session::SessionResult;
use crate::site::Site;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default, clap::ValueEnum)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SupportAudience {
    #[default]
    Isp,
    Landlord,
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default, clap::ValueEnum)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SupportLang {
    #[default]
    En,
    Uk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default, clap::ValueEnum)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RedactionLevel {
    None,
    #[default]
    Standard,
    Strict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum SupportFormat {
    #[default]
    Text,
    Md,
    Html,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReadinessLevel {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AskSeverity {
    Critical,
    High,
    Medium,
    Info,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportAsk {
    pub code: String,
    pub severity: AskSeverity,
    pub target: SupportAudience,
    pub summary: String,
    pub rationale: String,
    pub evidence_timestamps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReadinessAssessment {
    pub level: ReadinessLevel,
    pub warnings: Vec<String>,
    pub warning_codes: Vec<String>,
    pub do_not_file_isp_line_ticket: bool,
    pub suggested_audience: Option<SupportAudience>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AlreadyRuledOut {
    pub wired_ethernet_tested: bool,
    pub ntp_clock_synced: bool,
    pub wifi_power_save_off: bool,
    pub router_zero_reboots: bool,
    pub observer_faults_excluded: bool,
    pub load_incidents_excluded: bool,
    pub host_continuous_uptime: bool,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportIncidentRow {
    pub start_utc: String,
    pub start_local: String,
    pub duration_s: f64,
    pub iface: String,
    pub state: String,
    pub cause: String,
    pub detail: String,
    /// The analyzer could not attribute this outage (attribution `inconclusive`). It is not a
    /// network fault: the cause column holds the layer it would blame, if it could judge it.
    pub inconclusive: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportPack {
    pub generated_at: DateTime<Utc>,
    pub audience: SupportAudience,
    pub lang: SupportLang,
    pub redaction: RedactionLevel,
    pub title: String,
    pub verdict_headline: String,
    pub methodology: Vec<String>,
    pub readiness: ReadinessAssessment,
    pub ruled_out: AlreadyRuledOut,
    pub asks: Vec<SupportAsk>,
    pub findings: Vec<String>,
    /// What the sessions cannot prove, e.g. an ISP hop that was never found.
    pub session_limits: Vec<String>,
    pub points: Vec<SupportPointRow>,
    pub incidents: Vec<SupportIncidentRow>,
    /// Incidents in the log before the cut: `incidents` can hold fewer.
    pub incidents_total: u32,
    pub security_notes: Vec<String>,
    pub free_text_notes: Vec<String>,
    pub short_text: String,
}

#[derive(Debug, Clone)]
pub struct SupportOpts {
    pub audience: SupportAudience,
    pub lang: SupportLang,
    pub redaction: RedactionLevel,
    pub tolerance_s: f64,
}

impl Default for SupportOpts {
    fn default() -> Self {
        Self { audience: SupportAudience::Isp, lang: SupportLang::En, redaction: RedactionLevel::Standard, tolerance_s: 2.0 }
    }
}

pub struct SupportInput<'a> {
    pub sessions: &'a [SessionResult],
    pub site: Option<&'a Site>,
    pub router_audit: Option<&'a RouterAudit>,
    pub cve: Option<&'a CveLookupResponse>,
    pub router_log: &'a [RouterLine],
}
