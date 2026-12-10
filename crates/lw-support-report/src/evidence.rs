//! The evidence bundles in a pack (ADR 0018 D6, task 0427 part b). The pack reads only
//! `EvidenceView`s of the one loader (rule 1); it opens no file.
//!
//! `admin` gets each bundle as written (the writer redacted it, D5; the pack `Redactor` does not run
//! again). `isp` and `landlord` get a short time line: start, end and the layer per path; from a
//! log fact only its template id and time. `--evidence` adds samples (time, path, state) and events
//! (time, type). Each copied value is checked against an allow-list shape, so a text that a writer
//! put where it must not (a note, an SSID) never reaches these packs.

use crate::Audience;
use crate::model::{EvidenceBundle, PathState};
use crate::session::evidence::{BundleFile, EvidenceView, path_layers};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;

/// The bundles of the sessions of a pack, from the one loader.
#[derive(Debug, Clone, Default)]
pub struct PackEvidence {
    /// `--evidence`: also samples and events, by allowed fields only.
    pub lines: bool,
    pub views: Vec<EvidenceView>,
}

/// One path of an incident and its most frequent bad state.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportEvidencePath {
    pub iface: String,
    pub state: Option<PathState>,
}

/// A journal fact: the template id and the time only.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportLogFact {
    pub template: String,
    pub ts: DateTime<Utc>,
}

/// A sample: time, path, state.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportEvidenceSample {
    pub ts: DateTime<Utc>,
    pub iface: String,
    pub state: PathState,
}

/// An event: time and type.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportEvidenceEvent {
    pub ts: DateTime<Utc>,
    #[serde(rename = "type")]
    pub kind: String,
}

/// One bundle in a pack.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportEvidence {
    pub key: String,
    /// `outage`, `mark`, `report`.
    pub kind: String,
    /// The onset (the mark time for a mark).
    pub start: DateTime<Utc>,
    /// The end of the incident; `null` when no bundle was read.
    pub end: Option<DateTime<Utc>>,
    /// Why there is no bundle: `newer_format`, `missing`, `malformed`; `null` when it was read.
    pub note: Option<String>,
    pub paths: Vec<SupportEvidencePath>,
    pub log_facts: Vec<SupportLogFact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub samples: Option<Vec<SupportEvidenceSample>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub events: Option<Vec<SupportEvidenceEvent>>,
    /// `admin` only: the bundle as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub bundle: Option<Value>,
}

/// A code as the writer makes it (a template id, an event type): lower-case letters, digits, `_`.
fn code_shape(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// An interface name as the kernel allows it: at most 15 bytes, no space or `/`.
fn iface_shape(s: &str) -> bool {
    !s.is_empty() && s.len() <= 15 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn ts_of(v: &Value) -> Option<DateTime<Utc>> {
    v.get("ts")?.as_str()?.parse().ok()
}

fn str_of<'a>(v: &'a Value, key: &str, shape: fn(&str) -> bool) -> Option<&'a str> {
    v.get(key)?.as_str().filter(|s| shape(s))
}

fn log_fact(v: &Value) -> Option<SupportLogFact> {
    Some(SupportLogFact { template: str_of(v, "template", code_shape)?.to_owned(), ts: ts_of(v)? })
}

fn sample(v: &Value) -> Option<SupportEvidenceSample> {
    let state = serde_json::from_value(v.get("state")?.clone()).ok()?;
    Some(SupportEvidenceSample { ts: ts_of(v)?, iface: str_of(v, "iface", iface_shape)?.to_owned(), state })
}

fn event(v: &Value) -> Option<SupportEvidenceEvent> {
    Some(SupportEvidenceEvent { ts: ts_of(v)?, kind: str_of(v, "type", code_shape)?.to_owned() })
}

fn read_bundle(e: &mut SupportEvidence, b: &EvidenceBundle, paths: &[String], lines: bool, admin: bool) {
    e.end = Some(b.window.end);
    e.paths = path_layers(b, paths)
        .into_iter()
        .filter(|l| iface_shape(&l.iface))
        .map(|l| SupportEvidencePath { iface: l.iface, state: l.state })
        .collect();
    e.log_facts = b.log_facts.iter().filter_map(log_fact).collect();
    if lines {
        e.samples = Some(b.samples.iter().filter_map(sample).collect());
        e.events = Some(b.events.iter().filter_map(event).collect());
    }
    if admin {
        e.bundle = serde_json::to_value(b).ok();
    }
}

fn one(v: &EvidenceView, lines: bool, admin: bool) -> SupportEvidence {
    let entry = &v.item.entry;
    let mut e = SupportEvidence {
        key: entry.key.clone(),
        kind: entry.kind.as_str().to_owned(),
        start: entry.onset,
        end: None,
        note: None,
        paths: entry.paths.iter().filter(|p| iface_shape(p)).map(|p| SupportEvidencePath { iface: p.clone(), state: None }).collect(),
        log_facts: Vec::new(),
        samples: None,
        events: None,
        bundle: None,
    };
    match &v.bundle {
        BundleFile::Read(b) => read_bundle(&mut e, b, &entry.paths, lines, admin),
        BundleFile::Newer(_) => e.note = Some("newer_format".into()),
        BundleFile::Missing => e.note = Some("missing".into()),
        BundleFile::Malformed => e.note = Some("malformed".into()),
    }
    e
}

/// The evidence section of a pack; `None` when the sessions have no bundle entry (an older pack
/// keeps its JSON).
pub(crate) fn build(ev: &PackEvidence, audience: Audience) -> Option<Vec<SupportEvidence>> {
    let admin = audience == Audience::Admin;
    let out: Vec<SupportEvidence> = ev.views.iter().map(|v| one(v, ev.lines, admin)).collect();
    (!out.is_empty()).then_some(out)
}
