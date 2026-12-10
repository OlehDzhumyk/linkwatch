//! The incident evidence bundle and its index (ADR 0018): `<session>/evidence/<key>.json.gz` and
//! `<session>/evidence/index.json`.
//!
//! Format rule (the session format rule, docs/CONTRACTS.md): a new field is optional; a reader
//! ignores unknown fields; a rename, a removal or a new meaning needs a step of
//! [`EVIDENCE_SCHEMA_VERSION`]. A reader skips a file with a higher `v` and says "newer bundle
//! format". `testdata/compat/evidence/` pins one v1 bundle and one v1 index.
//!
//! The lines of a bundle are redacted copies of stored lines (`lw-store`, `evidence/redact.rs`): plain
//! JSON objects with `ts` and `type`, and only the fields of the allow-list.

use super::{PathState, Verdict};
use crate::daily_summary::DailyCanary;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// Task 0431: the evidence level types live here so model.rs stays at 500 lines.
#[path = "evidence_level.rs"]
mod evidence_level;
pub use evidence_level::{EvidenceLevel, EvidenceLevelEvent, LevelSource, LevelWhy};
// Task 0226: the trace and Path MTU types live here so model.rs stays at 500 lines.
#[path = "trace.rs"]
mod trace;
pub use trace::{HopAnswer, HopClass, PathTrace, PmtuEvent, PmtuRole, PmtuSize, PmtuTrigger, TraceHop, TraceStop, TraceTrigger};
// Task 0226: re-exports of model.rs, moved here for the same reason; `pub use evidence::*` keeps the paths.
pub use super::ipv6_mode::Ipv6Mode;
pub use super::log_fact::{LogFact, LogNotSeen, LogTemplate};
pub use super::probe::ProbeResult;
pub use super::readiness::StartReadiness;

/// The format version of a bundle and of the index that this build writes and reads.
pub const EVIDENCE_SCHEMA_VERSION: u32 = 1;

/// What made a bundle (ADR 0018 D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    /// A live outage ended.
    Outage,
    /// A person's mark.
    Mark,
    /// The daily summary job found a report incident that no bundle overlaps.
    Report,
    /// A kind of a newer version.
    #[serde(other)]
    Other,
}

impl EvidenceKind {
    /// The name in a key and in JSON.
    pub const fn as_str(self) -> &'static str {
        match self {
            EvidenceKind::Outage => "outage",
            EvidenceKind::Mark => "mark",
            EvidenceKind::Report => "report",
            EvidenceKind::Other => "other",
        }
    }
}

/// The state of the file of one index entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceStatus {
    /// The store took the trigger and has not written the file yet (ADR 0018 D4 rule 2).
    Pending,
    Written,
    NotWritten,
    #[serde(other)]
    Other,
}

/// Why an entry has no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotWrittenReason {
    /// The 5 MB of the onset day are used (ADR 0013 D7) and the incident is not network-caused.
    DailyLimit,
    MarkLimit,
    /// The writer was in `events_only` or `stopped` (low disk).
    DiskMode,
    /// The entry was pending for more than `PENDING_MAX` (1 h).
    Failed,
    #[serde(other)]
    Other,
}

/// Whether the daily summary job stored the report part (ADR 0018 D2 rule 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportState {
    #[default]
    NotMade,
    Made,
    NoIncident,
    #[serde(other)]
    Other,
}

/// The report part: codes of the analyzer, stored by the daily summary job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportPart {
    pub verdict: Verdict,
    /// The snake_case name of `analyze::attribution::Attribution`.
    pub attribution: String,
    /// `low`, `medium` or `high`.
    pub confidence: String,
    /// The masking reasons, by code.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blinds: Vec<String>,
    pub incident_start: DateTime<Utc>,
}

/// One trigger in `index.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceEntry {
    /// `<kind>-<YYYYMMDDTHHMMSSZ of onset>`, then `-2`, `-3` in the same second.
    pub key: String,
    pub kind: EvidenceKind,
    /// The window.
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    /// The outage onset (the mark time for a mark). Its UTC day is the match day and the D7 count day.
    pub onset: DateTime<Utc>,
    /// The interfaces with a bad state in the outage; empty for a mark.
    #[serde(default)]
    pub paths: Vec<String>,
    pub status: EvidenceStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<NotWrittenReason>,
    /// The file length when `written`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written_at: Option<DateTime<Utc>>,
    /// The bundle is over `BUNDLE_TARGET_BYTES` after the largest cut (ADR 0018 D3 rule 2).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub over_target: bool,
    /// Absent: not known (it counts as network-caused for the budget).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_caused: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<ReportPart>,
    #[serde(default)]
    pub report_state: ReportState,
}

/// `index.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceIndex {
    pub v: u32,
    #[serde(default)]
    pub entries: Vec<EvidenceEntry>,
}

impl Default for EvidenceIndex {
    fn default() -> Self {
        Self { v: EVIDENCE_SCHEMA_VERSION, entries: Vec::new() }
    }
}

/// A middle span of a long window kept as aggregates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CutSpan {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub step_s: u64,
}

/// The window of a bundle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceWindow {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub onset: DateTime<Utc>,
    pub end: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut: Vec<CutSpan>,
}

/// One path in one step of a cut span.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceAggregate {
    pub iface: String,
    pub from: DateTime<Utc>,
    pub step_s: u64,
    pub ticks: u32,
    /// Ticks with a state other than `ok` and `unknown` (a count, not the outage rule).
    pub not_ok_ticks: u32,
    /// The most frequent of those states.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_not_ok: Option<PathState>,
    /// RTT medians per layer (ms) of the answered probes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gw_rtt_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isp_rtt_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net_rtt_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns_rtt_ms: Option<f64>,
}

/// The live verdict at the window end and the 0435 live health mark, as the run gave them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceLive {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    /// Absent: canary health unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canary: Option<DailyCanary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_caused: Option<bool>,
}

/// Why a source has no data in a span. Unknown, never good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotSeenWhy {
    NoPermission,
    Level,
    NotLinux,
    NotConfigured,
    /// Retention removed the day files before the bundle was written.
    NotKept,
    Gap,
    #[serde(other)]
    Other,
}

/// A source with no data in a span of the window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceNotSeen {
    /// The section name (`samples`, `log_facts`, ...).
    pub source: String,
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub why: NotSeenWhy,
}

/// One bundle (ADR 0018 D3). Every section is optional. No session id: it holds the point slug.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceBundle {
    pub v: u32,
    pub key: String,
    pub kind: EvidenceKind,
    /// The linkwatch version that wrote it.
    pub generator: String,
    pub window: EvidenceWindow,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aggregates: Vec<EvidenceAggregate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wifi: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scan: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log_facts: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub counters: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub host: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<EvidenceLive>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_seen: Vec<EvidenceNotSeen>,
}

/// Only `v`, to tell a newer file from a broken one.
#[derive(Deserialize)]
struct VersionOnly {
    v: u32,
}

/// What a reader gets from a bundle or index text.
#[derive(Debug, Clone, PartialEq)]
pub enum EvidenceRead<T> {
    Read(T),
    /// A newer format (`v` in it): skipped, "newer bundle format".
    Newer(u32),
    Malformed,
}

/// Reads a bundle or an index by the version rule: a higher `v` is never parsed further.
pub fn evidence_read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> EvidenceRead<T> {
    match serde_json::from_slice::<VersionOnly>(bytes) {
        Ok(h) if h.v > EVIDENCE_SCHEMA_VERSION => EvidenceRead::Newer(h.v),
        Ok(_) => serde_json::from_slice(bytes).map_or(EvidenceRead::Malformed, EvidenceRead::Read),
        Err(_) => EvidenceRead::Malformed,
    }
}
