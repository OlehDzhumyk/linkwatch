//! The JSON of the evidence readers (ADR 0018 D6): `GET /api/sessions/{id}/evidence[/{key}]` and
//! `linkwatch evidence --format json` send the same shapes. Codes, not words: a surface translates
//! them. The bundle goes out as written (redacted by the writer, D5).

use super::{BundleFile, EvidenceItem, EvidenceList, EvidenceView, path_layers};
use crate::model::verdict_stored::in_full;
use crate::model::{EvidenceBundle, PathState, ReportPart, Verdict};
use chrono::{DateTime, Utc};
use serde::Serialize;

/// The snake_case JSON name of a code enum.
fn code<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

/// The list of a session.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EvidenceListBody {
    /// The `v` of an index of a newer format: no entry is shown ("newer bundle format").
    pub newer_format: Option<u32>,
    /// Oldest first.
    pub entries: Vec<EvidenceEntryBody>,
}

/// One index entry and what the reader derives.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EvidenceEntryBody {
    pub key: String,
    /// `outage`, `mark`, `report`.
    pub kind: String,
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub onset: DateTime<Utc>,
    pub paths: Vec<String>,
    /// `pending`, `written`, `not_written`.
    pub status: String,
    /// For `not_written`: `daily_limit`, `mark_limit`, `disk_mode`, `failed`.
    pub reason: Option<String>,
    pub bytes: Option<u64>,
    pub over_target: bool,
    pub network_caused: Option<bool>,
    /// An owner read the bundle (`read/<key>`).
    pub read: bool,
    /// `made`, `not_made_yet`, `not_summarized`, `no_incident` (ADR 0018 D2 rule 5).
    pub report_note: String,
    pub report: Option<EvidenceReportBody>,
}

/// The report part that the daily summary job stored.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EvidenceReportBody {
    pub verdict: Verdict,
    pub attribution: String,
    pub confidence: String,
    pub blinds: Vec<String>,
    pub incident_start: DateTime<Utc>,
}

/// One path of a bundle and its most frequent bad state (`null`: none in the bundle).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EvidenceLayerBody {
    pub iface: String,
    pub state: Option<PathState>,
}

/// One bundle with its entry.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EvidenceViewBody {
    pub entry: EvidenceEntryBody,
    /// `read`; `newer_format` (skipped); `missing` (`pending`, `not_written`, or the file is gone);
    /// `malformed`.
    pub bundle_state: String,
    /// The `v` of a bundle of a newer format.
    pub newer_format: Option<u32>,
    pub layers: Vec<EvidenceLayerBody>,
    /// The bundle as written, when `bundle_state` is `read`; a verdict has its full name.
    pub bundle: Option<serde_json::Value>,
}

/// The bundle for the web API (`verdict_stored::in_full`).
fn shown(b: &EvidenceBundle) -> Option<serde_json::Value> {
    let mut v = serde_json::to_value(b).ok()?;
    in_full(&mut v);
    Some(v)
}

impl EvidenceReportBody {
    fn of(r: &ReportPart) -> Self {
        Self {
            verdict: r.verdict,
            attribution: r.attribution.clone(),
            confidence: r.confidence.clone(),
            blinds: r.blinds.clone(),
            incident_start: r.incident_start,
        }
    }
}

impl EvidenceEntryBody {
    pub fn of(i: &EvidenceItem) -> Self {
        let e = &i.entry;
        Self {
            key: e.key.clone(),
            kind: e.kind.as_str().to_owned(),
            from: e.from,
            to: e.to,
            onset: e.onset,
            paths: e.paths.clone(),
            status: code(&e.status),
            reason: e.reason.as_ref().map(code),
            bytes: e.bytes,
            over_target: e.over_target,
            network_caused: e.network_caused,
            read: i.read,
            report_note: i.report.code().to_owned(),
            report: e.report.as_ref().map(EvidenceReportBody::of),
        }
    }
}

impl EvidenceListBody {
    pub fn of(l: &EvidenceList) -> Self {
        match l {
            EvidenceList::Read(items) => Self { newer_format: None, entries: items.iter().map(EvidenceEntryBody::of).collect() },
            EvidenceList::Newer(v) => Self { newer_format: Some(*v), entries: Vec::new() },
        }
    }
}

impl EvidenceViewBody {
    pub fn of(v: &EvidenceView) -> Self {
        let entry = EvidenceEntryBody::of(&v.item);
        let (state, newer, layers, bundle) = match &v.bundle {
            BundleFile::Read(b) => {
                let layers = path_layers(b, &v.item.entry.paths).into_iter().map(|l| EvidenceLayerBody { iface: l.iface, state: l.state });
                ("read", None, layers.collect(), shown(b))
            }
            BundleFile::Newer(n) => ("newer_format", Some(*n), Vec::new(), None),
            BundleFile::Missing => ("missing", None, Vec::new(), None),
            BundleFile::Malformed => ("malformed", None, Vec::new(), None),
        };
        Self { entry, bundle_state: state.to_owned(), newer_format: newer, layers, bundle }
    }
}
