//! The public types of the support pack: options, input and the pack itself. Data only; the
//! rules that fill them are in the crate root.

use super::{Audience, Severity, SupportPointRow};
use crate::analyze::RouterLine;
use crate::evidence::{IncidentSpan, PackEvidence, SupportEvidence};
use crate::router::{CveLookupResponse, RouterAudit};
use crate::session::SessionResult;
use crate::site::Site;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default, clap::ValueEnum)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SupportLang {
    #[default]
    En,
    Uk,
}

/// What a pack hides. It has no `Default`: the level without a choice depends on the reader
/// ([`RedactionLevel::default_for`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, clap::ValueEnum)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RedactionLevel {
    /// Only file paths and secrets are hidden.
    None,
    /// Shows IP addresses, Wi-Fi names, the name of the computer and the names of the points.
    Standard,
    /// Hides these too.
    Strict,
}

impl RedactionLevel {
    /// The level of a pack when nobody chose one (task 0763), the one place of this rule: a pack
    /// for a reader outside the home is strict; the `admin` pack stays with the person.
    pub fn default_for(audience: Audience) -> Self {
        match audience {
            Audience::Isp | Audience::Landlord => Self::Strict,
            Audience::Admin => Self::Standard,
        }
    }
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

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportAsk {
    pub code: String,
    pub severity: Severity,
    pub target: Audience,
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
    pub suggested_audience: Option<Audience>,
    /// The person chooses the recipient before a pack to the provider (`pack_rules::readiness`).
    pub choose_recipient: bool,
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
    pub audience: Audience,
    pub lang: SupportLang,
    pub redaction: RedactionLevel,
    pub title: String,
    pub verdict_headline: String,
    pub methodology: Vec<String>,
    pub readiness: ReadinessAssessment,
    pub ruled_out: AlreadyRuledOut,
    pub asks: Vec<SupportAsk>,
    pub findings: Vec<String>,
    /// What the sessions cannot prove, e.g. the line or the internet when the ISP hop was not seen.
    pub session_limits: Vec<String>,
    pub points: Vec<SupportPointRow>,
    pub incidents: Vec<SupportIncidentRow>,
    /// Incidents in the log before the cut: `incidents` can hold fewer.
    pub incidents_total: u32,
    pub security_notes: Vec<String>,
    pub free_text_notes: Vec<String>,
    pub short_text: String,
    /// The evidence bundles of the sessions (task 0427 part b); absent when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub evidence: Option<Vec<SupportEvidence>>,
    /// The marks "bad now" of the sessions (task 0428); the note in an `admin` pack only.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Vec<crate::marks::SupportMark>>,
    /// `session_limits` for the ticket text (`findings::Limits::ticket`). Not in the JSON.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub(crate) ticket_limits: Vec<String>,
    /// The time and path of each incident row: the bundles a pack may carry. Not in the JSON.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub(crate) listed: Vec<IncidentSpan>,
}

#[derive(Debug, Clone)]
pub struct SupportOpts {
    pub audience: Audience,
    pub lang: SupportLang,
    /// The level that the person chose; `None`: the default of the audience ([`Self::level`]).
    pub redaction: Option<RedactionLevel>,
    pub tolerance_s: f64,
    /// The evidence bundles of the sessions, from the one loader (ADR 0018 D6 rule 1).
    pub evidence: PackEvidence,
}

impl SupportOpts {
    /// The level of the pack: the choice of the person, else the default of the audience.
    pub fn level(&self) -> RedactionLevel {
        self.redaction.unwrap_or_else(|| RedactionLevel::default_for(self.audience))
    }
}

impl Default for SupportOpts {
    fn default() -> Self {
        Self { audience: Audience::Isp, lang: SupportLang::En, redaction: None, tolerance_s: 2.0, evidence: PackEvidence::default() }
    }
}

pub struct SupportInput<'a> {
    pub sessions: &'a [SessionResult],
    pub site: Option<&'a Site>,
    pub router_audit: Option<&'a RouterAudit>,
    pub cve: Option<&'a CveLookupResponse>,
    pub router_log: &'a [RouterLine],
}
