//! The evidence bundles in a pack (ADR 0018 D6, task 0427 part b). The pack reads only
//! `EvidenceView`s of the one loader (rule 1); it opens no file.
//!
//! `admin` gets each bundle as written (the writer redacted it, D5; the pack `Redactor` does not run
//! again). `isp` and `landlord` get a short time line: start, end and the layer per path; from a
//! log fact only its template id and time. `--evidence` adds samples (time, path, state) and events
//! (time, type). Each copied value is checked against an allow-list shape, so a text that a writer
//! put where it must not (a note, an SSID) never reaches these packs. A path name made from a MAC
//! (the index `paths`, the samples of an older bundle) becomes its alias (`iface_alias`, task 0490);
//! in the `admin` copy of an older bundle too (review 0540 f5).

use crate::model::{EvidenceBundle, EvidenceEntry, EvidenceKind, PathState, alias_mac_names, iface_alias};
use crate::session::evidence::{BundleFile, EvidenceView, path_layers};
use crate::{Audience, SupportPack};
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

/// The time and the path of one listed incident (a row of the incident table).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IncidentSpan {
    pub(crate) start: DateTime<Utc>,
    pub(crate) end: DateTime<Utc>,
    pub(crate) iface: String,
}

impl IncidentSpan {
    /// The bundle entry `e` belongs to this incident: an `outage` or `report` entry whose window
    /// overlaps it and whose paths name its path (by alias: a crash entry can hold the alias of a
    /// MAC-form path, task 0486); a `mark` whose time is in it (ADR 0018 D2 rule 5 words, without
    /// the `MARK_NEAR_S` reach).
    fn holds(&self, e: &EvidenceEntry) -> bool {
        match e.kind {
            EvidenceKind::Outage | EvidenceKind::Report => {
                let path = iface_alias(&self.iface);
                e.from <= self.end && e.to >= self.start && e.paths.iter().any(|p| iface_alias(p) == path)
            }
            EvidenceKind::Mark => self.start <= e.onset && e.onset <= self.end,
            EvidenceKind::Other => false,
        }
    }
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
    Some(SupportEvidenceSample { ts: ts_of(v)?, iface: iface_alias(str_of(v, "iface", iface_shape)?).into_owned(), state })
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
        e.bundle = serde_json::to_value(b).ok().map(|mut v| {
            alias_names(&mut v);
            v
        });
    }
}

/// A MAC-form path name in every string and object key of `v` becomes its alias: a bundle of a
/// writer before task 0486 holds the raw name (review 0540 f5). Two keys that become one: the
/// first in key order stays, as in the guest view.
fn alias_names(v: &mut Value) {
    match v {
        Value::String(s) => {
            if let std::borrow::Cow::Owned(t) = alias_mac_names(s) {
                *s = t;
            }
        }
        Value::Array(a) => a.iter_mut().for_each(alias_names),
        Value::Object(m) => {
            for (k, mut x) in std::mem::take(m) {
                alias_names(&mut x);
                m.entry(alias_mac_names(&k).into_owned()).or_insert(x);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// The path rows of an index entry: each alias once, in the entry order, as `path_layers` names
/// them for a read bundle (two MAC-form names of one kind share one alias).
fn entry_paths(paths: &[String]) -> Vec<SupportEvidencePath> {
    let mut out: Vec<SupportEvidencePath> = Vec::new();
    for iface in paths.iter().filter(|p| iface_shape(p)).map(|p| iface_alias(p).into_owned()) {
        if !out.iter().any(|x| x.iface == iface) {
            out.push(SupportEvidencePath { iface, state: None });
        }
    }
    out
}

fn one(v: &EvidenceView, lines: bool, admin: bool) -> SupportEvidence {
    let entry = &v.item.entry;
    let mut e = SupportEvidence {
        key: entry.key.clone(),
        kind: entry.kind.as_str().to_owned(),
        start: entry.onset,
        end: None,
        note: None,
        paths: entry_paths(&entry.paths),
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

/// The evidence section of a pack: the views of the listed incidents only (ADR 0018 D6); `None`
/// when there is none (an older pack keeps its JSON).
fn build(ev: &PackEvidence, audience: Audience, listed: &[IncidentSpan]) -> Option<Vec<SupportEvidence>> {
    let admin = audience == Audience::Admin;
    let lists = |v: &&EvidenceView| listed.iter().any(|s| s.holds(&v.item.entry));
    let out: Vec<SupportEvidence> = ev.views.iter().filter(lists).map(|v| one(v, ev.lines, admin)).collect();
    (!out.is_empty()).then_some(out)
}

impl SupportPack {
    /// The pack lists the incident of the bundle entry `e`: a reader opens only these bundles.
    pub fn lists(&self, e: &EvidenceEntry) -> bool {
        self.listed.iter().any(|s| s.holds(e))
    }

    /// Puts the bundles of the listed incidents from `ev` in the pack (the others are dropped) and
    /// renders the ticket text again.
    pub fn add_evidence(&mut self, ev: &PackEvidence) {
        self.evidence = build(ev, self.audience, &self.listed);
        self.short_text = crate::render::render_short_text(self);
    }
}

#[cfg(test)]
mod tests {
    use super::IncidentSpan;
    use crate::model::{EvidenceEntry, EvidenceIndex};

    const INDEX: &str = include_str!("../../../testdata/compat/evidence/index-v1.json");
    const MAC_NAME: &str = "wlx00c0ca123456";

    /// Task 0486 (ADR 0018 D5 MAC row): an entry of a MAC-form path belongs to its incident when
    /// its `paths` hold the stored name or the alias (a crash entry whose day files were gone).
    #[test]
    fn an_entry_of_a_mac_form_path_belongs_to_its_incident() {
        let i: EvidenceIndex = serde_json::from_str(INDEX).unwrap();
        let mut e: EvidenceEntry = i.entries[0].clone();
        let span = IncidentSpan { start: e.onset, end: e.onset, iface: MAC_NAME.into() };
        for (paths, holds) in [(MAC_NAME, true), ("wifi-usb", true), ("wlo1", false)] {
            e.paths = vec![paths.into()];
            assert_eq!(span.holds(&e), holds, "{paths}");
        }
    }

    /// Review r1 f4: two MAC-form names of one kind in an entry give one path row, as
    /// `path_layers` does for a read bundle. A bundle that is missing keeps the entry paths only.
    #[test]
    fn two_mac_form_names_of_one_kind_give_one_path_row() {
        use crate::session::evidence::{BundleFile, EvidenceItem, EvidenceView, ReportNote};
        let i: EvidenceIndex = serde_json::from_str(INDEX).unwrap();
        let mut entry: EvidenceEntry = i.entries[0].clone();
        entry.paths = vec![MAC_NAME.into(), "wlo1".into(), "wlx00c0ca654321".into()];
        let v = EvidenceView { item: EvidenceItem { entry, read: false, report: ReportNote::NotMadeYet }, bundle: BundleFile::Missing };
        let paths: Vec<String> = super::one(&v, false, false).paths.into_iter().map(|p| p.iface).collect();
        assert_eq!(paths, ["wifi-usb", "wlo1"]);
    }

    /// Review 0540 f5: an admin pack copies a bundle as written; a bundle of a writer before task
    /// 0486 holds the raw MAC-form name, also as the key of the power save map. Both become the
    /// alias; the rest of the bundle does not change.
    #[test]
    fn an_admin_pack_copies_an_old_bundle_with_aliases() {
        use crate::session::evidence::{BundleFile, EvidenceItem, EvidenceView, ReportNote};
        let i: EvidenceIndex = serde_json::from_str(INDEX).unwrap();
        let entry: EvidenceEntry = i.entries[0].clone();
        let raw = include_str!("../../../testdata/compat/evidence/bundle-v1.json")
            .replace("wlo1", MAC_NAME)
            .replace(r#""cpu_pct": 3.5,"#, &format!(r#""cpu_pct": 3.5, "wifi_power_save": {{"{MAC_NAME}": true}},"#));
        let bundle = Box::new(serde_json::from_str(&raw).unwrap());
        let v = EvidenceView { item: EvidenceItem { entry, read: true, report: ReportNote::NotMadeYet }, bundle: BundleFile::Read(bundle) };
        let copied = super::one(&v, false, true).bundle.expect("an admin pack copies the bundle");
        let text = copied.to_string();
        assert!(!text.contains("wlx") && !text.contains("00c0ca"), "{text}");
        assert_eq!(copied["host"][0]["wifi_power_save"], serde_json::json!({ "wifi-usb": true }));
        assert_eq!(copied["wifi"][0]["iface"], "wifi-usb");
        let mut want: serde_json::Value = serde_json::from_str(&raw.replace(MAC_NAME, "wifi-usb")).unwrap();
        want.as_object_mut().unwrap().retain(|k, _| copied.get(k).is_some());
        assert_eq!(copied, want, "only the names change");
    }
}
