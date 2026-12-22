//! The reader of the NVD answers (API 2.0): one page into normalized records.
//!
//! The shape comes from the public schema of NVD (`cve_api_json_2.0.schema`, version 2.2.4). Each
//! part lists the fields that we know. A field that is not in the list gives the part the mark
//! `extra`, and a marked part proves nothing (spec §4.4). A known field with another type makes the
//! whole record unreadable.

mod texts;

use super::request::PAGE_SIZE;
use crate::vuln::limits::MAX_PARTS;
use crate::vuln::records::{CnaItem, CnaVersion, CpeMatch, CveRecord, NvdConfig, NvdNode};
use crate::vuln::types::KevInfo;
use serde::de::{Error, IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::fmt;

pub(super) use texts::has_short_texts;

/// An entry with more values is not read: an empty object of 3 bytes needs up to 300 bytes in memory
/// while we read it. The largest real record had 251 parts with 8 values or less each (2026-12-22).
const MAX_ENTRY_VALUES: usize = 50_000;

/// One page of an answer.
pub(super) struct Page {
    /// `totalResults`: the number of records that NVD has for the query.
    pub total: u32,
    /// The number of entries in the list, readable or not. `fetch.rs` compares it with the total: a
    /// record that the reader cannot read must not disappear.
    pub entries: u32,
    /// The entries that the reader could read.
    pub records: Vec<CveRecord>,
}

impl Page {
    /// `None`: this is not a whole NVD answer.
    pub fn read(body: &[u8]) -> Option<Self> {
        let page: RawPage = serde_json::from_slice(body).ok()?;
        let Entries { count, records } = page.vulnerabilities;
        Some(Self { total: page.total_results, entries: count, records })
    }
}

/// `CVE-2026-0001`: the year, then at least four digits.
pub(super) fn is_cve_id(text: &str) -> bool {
    let is_number = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let parts = text.strip_prefix("CVE-").and_then(|rest| rest.split_once('-'));
    parts.is_some_and(|(year, number)| year.len() == 4 && number.len() >= 4 && is_number(year) && is_number(number))
}

/// JSON text has no more values than this, and the memory for them grows with the number. A sign in a
/// text counts too, so the true number can be lower.
pub(super) fn most_values(json: &[u8]) -> usize {
    1 + json.iter().filter(|b| matches!(b, b',' | b'[' | b'{')).count()
}

/// The other fields of a page (`format`, `timestamp`) say nothing about a record.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPage {
    total_results: u32,
    vulnerabilities: Entries,
}

/// The list of a page. It keeps only what the reader can read, one entry after the other: a list of
/// small wrong values must not fill the memory of the host.
#[derive(Default)]
struct Entries {
    count: u32,
    records: Vec<CveRecord>,
}

impl<'de> Deserialize<'de> for Entries {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(EntriesVisitor)
    }
}

struct EntriesVisitor;

impl<'de> Visitor<'de> for EntriesVisitor {
    type Value = Entries;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "a list of at most {PAGE_SIZE} entries")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Entries, A::Error> {
        let (mut entries, mut parts) = (Entries::default(), 0);
        while let Some(entry) = list.next_element::<&RawValue>()? {
            if entries.count == PAGE_SIZE {
                return Err(A::Error::custom("too many entries"));
            }
            entries.count += 1;
            // The record that does not fit is an unreadable one. The records before it stay found.
            if let Some(record) = read_entry(entry.get()).filter(|record| parts + record.parts() <= MAX_PARTS) {
                parts += record.parts();
                entries.records.push(record);
            }
        }
        Ok(entries)
    }
}

/// `None`: we cannot read it. It must not stop the read of the other entries.
fn read_entry(json: &str) -> Option<CveRecord> {
    let entry = Some(json).filter(|json| most_values(json.as_bytes()) <= MAX_ENTRY_VALUES)?;
    let record = serde_json::from_str::<RawEntry>(entry).ok()?.into_record()?;
    has_short_texts(&record).then_some(record)
}

/// The fields of a part that its struct does not list.
type Rest = BTreeMap<String, IgnoredAny>;

/// A field that is not in `dropped` either. `dropped`: we know these fields, and no rule reads them.
fn has_unknown(rest: &Rest, dropped: &[&str]) -> bool {
    rest.keys().any(|key| !dropped.contains(&key.as_str()))
}

#[derive(Deserialize)]
struct RawEntry<'a> {
    #[serde(borrow)]
    cve: RawCve<'a>,
    #[serde(flatten)]
    rest: Rest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCve<'a> {
    id: String,
    #[serde(default)]
    vuln_status: String,
    published: Option<String>,
    cisa_exploit_add: Option<String>,
    cisa_action_due: Option<String>,
    cisa_required_action: Option<String>,
    #[serde(default)]
    descriptions: Vec<RawText>,
    /// [`scores`] reads it.
    #[serde(borrow)]
    metrics: Option<&'a RawValue>,
    #[serde(default)]
    affected: Vec<RawAffected>,
    #[serde(default)]
    configurations: Vec<RawConfig>,
    #[serde(flatten)]
    rest: Rest,
}

/// The list at [`CveRecord`] says why each of them is dropped.
const DROPPED_OF_CVE: [&str; 10] = [
    "sourceIdentifier",
    "lastModified",
    "references",
    "weaknesses",
    "cveTags",
    "cisaVulnerabilityName",
    "vendorComments",
    "evaluatorComment",
    "evaluatorSolution",
    "evaluatorImpact",
];

impl RawEntry<'_> {
    fn into_record(self) -> Option<CveRecord> {
        let cve = self.cve;
        if !is_cve_id(&cve.id) {
            return None;
        }
        let extra = has_unknown(&self.rest, &[])
            || has_unknown(&cve.rest, &DROPPED_OF_CVE)
            || cve.affected.iter().any(|affected| has_unknown(&affected.rest, &["source"]));
        let (cvss_nvd_primary, cvss_cna) = scores(cve.metrics);
        let kev = cve.cisa_exploit_add.map(|added| KevInfo {
            added: Some(added),
            due: cve.cisa_action_due,
            required_action: cve.cisa_required_action,
        });
        Some(CveRecord {
            id: cve.id,
            status: cve.vuln_status,
            summary: cve.descriptions.into_iter().find(|text| text.lang == "en").map(|text| text.value).unwrap_or_default(),
            // The day of `2026-03-01T10:15:00.000`.
            published: cve.published.map(|time| time.chars().take(10).collect()),
            cvss_nvd_primary,
            cvss_cna,
            kev,
            configurations: cve.configurations.into_iter().map(RawConfig::into_config).collect(),
            cna: cve.affected.into_iter().flat_map(|affected| affected.affected_data).map(RawItem::into_item).collect(),
            extra,
        })
    }
}

#[derive(Deserialize)]
struct RawText {
    lang: String,
    value: String,
}

/// The scores of a record, the newest CVSS version first. No rule reads a score, so a part with
/// another type gives no score, and the record stays readable. For this each level keeps the text of
/// the next one, and [`read`] reads it as one fixed type.
///
/// Not as a `serde_json::Value`: that type reads the text of the key `$serde_json::private::RawValue`
/// as more JSON, so the depth and the number of the values are not those of the entry.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMetrics<'a> {
    #[serde(borrow)]
    cvss_metric_v40: Option<&'a RawValue>,
    cvss_metric_v31: Option<&'a RawValue>,
    cvss_metric_v30: Option<&'a RawValue>,
    cvss_metric_v2: Option<&'a RawValue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMetric<'a> {
    #[serde(borrow)]
    source: Option<&'a RawValue>,
    r#type: Option<&'a RawValue>,
    cvss_data: Option<&'a RawValue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCvss<'a> {
    #[serde(borrow)]
    base_score: Option<&'a RawValue>,
}

/// `None`: the part is absent, or it has another type.
fn read<'a, T: Deserialize<'a>>(part: Option<&'a RawValue>) -> Option<T> {
    serde_json::from_str(part?.get()).ok()
}

/// The score of NVD, and the first score of another source. A CNA can have the type `Primary` too, so
/// the source decides.
fn scores(metrics: Option<&RawValue>) -> (Option<f32>, Option<f32>) {
    let Some(metrics) = read::<RawMetrics>(metrics) else { return (None, None) };
    let (mut nvd, mut cna) = (None, None);
    let versions = [metrics.cvss_metric_v40, metrics.cvss_metric_v31, metrics.cvss_metric_v30, metrics.cvss_metric_v2];
    let metrics = versions.into_iter().filter_map(read::<Vec<&RawValue>>).flatten();
    for metric in metrics.filter_map(|metric| read::<RawMetric>(Some(metric))) {
        let score = read::<RawCvss>(metric.cvss_data).and_then(|cvss| read::<f64>(cvss.base_score));
        let Some(score) = score.filter(|score| (0.0..=10.0).contains(score)).map(|score| score as f32) else { continue };
        let is_nvd = read::<String>(metric.source).as_deref() == Some("nvd@nist.gov");
        let is_primary = read::<String>(metric.r#type).as_deref() == Some("Primary");
        match (is_nvd, is_primary) {
            (true, true) => nvd = nvd.or(Some(score)),
            (true, false) => {}
            (false, _) => cna = cna.or(Some(score)),
        }
    }
    (nvd, cna)
}

#[derive(Deserialize)]
struct RawConfig {
    #[serde(default)]
    nodes: Vec<RawNode>,
    operator: Option<String>,
    negate: Option<bool>,
    #[serde(flatten)]
    rest: Rest,
}

impl RawConfig {
    fn into_config(self) -> NvdConfig {
        let nodes = self.nodes.into_iter().map(RawNode::into_node).collect();
        NvdConfig { nodes, operator: self.operator, negate: self.negate, extra: has_unknown(&self.rest, &[]) }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawNode {
    operator: Option<String>,
    negate: Option<bool>,
    #[serde(default)]
    cpe_match: Vec<RawMatch>,
    #[serde(flatten)]
    rest: Rest,
}

impl RawNode {
    fn into_node(self) -> NvdNode {
        let cpe_match = self.cpe_match.into_iter().map(RawMatch::into_match).collect();
        NvdNode { operator: self.operator, negate: self.negate, cpe_match, extra: has_unknown(&self.rest, &[]) }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMatch {
    vulnerable: bool,
    criteria: String,
    version_start_including: Option<String>,
    version_start_excluding: Option<String>,
    version_end_including: Option<String>,
    version_end_excluding: Option<String>,
    #[serde(flatten)]
    rest: Rest,
}

impl RawMatch {
    fn into_match(self) -> CpeMatch {
        CpeMatch {
            vulnerable: self.vulnerable,
            criteria: self.criteria,
            start_including: self.version_start_including,
            start_excluding: self.version_start_excluding,
            end_including: self.version_end_including,
            end_excluding: self.version_end_excluding,
            extra: has_unknown(&self.rest, &["matchCriteriaId"]),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAffected {
    #[serde(default)]
    affected_data: Vec<RawItem>,
    #[serde(flatten)]
    rest: Rest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawItem {
    vendor: Option<String>,
    product: Option<String>,
    default_status: Option<String>,
    #[serde(default)]
    versions: Vec<RawVersion>,
    #[serde(default)]
    cpes: Vec<String>,
    #[serde(flatten)]
    rest: Rest,
}

impl RawItem {
    fn into_item(self) -> CnaItem {
        CnaItem {
            vendor: self.vendor,
            product: self.product,
            default_status: self.default_status,
            versions: self.versions.into_iter().map(RawVersion::into_version).collect(),
            cpes: self.cpes,
            extra: has_unknown(&self.rest, &["modules"]),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawVersion {
    version: String,
    status: String,
    version_type: Option<String>,
    less_than: Option<String>,
    less_than_or_equal: Option<String>,
    #[serde(flatten)]
    rest: Rest,
}

impl RawVersion {
    fn into_version(self) -> CnaVersion {
        CnaVersion {
            version: self.version,
            status: self.status,
            version_type: self.version_type,
            less_than: self.less_than,
            less_than_or_equal: self.less_than_or_equal,
            extra: has_unknown(&self.rest, &[]),
        }
    }
}

#[cfg(test)]
mod tests;
