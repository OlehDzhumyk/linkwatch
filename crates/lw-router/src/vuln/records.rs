//! The normalized CVE records. The NVD answers and the bundle both parse into them (task 0619).
//!
//! `extra` is the mark of a part that has a field that the reader does not know. The reader must
//! set it, and it stays in the saved file: a marked part proves nothing (spec §4.4). A reader that
//! drops an unknown field without this mark can give a false "not affected".
//! The texts stay as the source wrote them; `applies.rs` parses them.

use super::limits::MAX_TEXT_BYTES;
use super::products::ProductId;
use super::types::{KevInfo, SourceStatus};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The records of one product, with the state of the sources that gave them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordSet {
    /// The product of the queries. Records of another product are not used.
    pub product: ProductId,
    /// One record for each CVE id.
    pub records: Vec<CveRecord>,
    /// The CISA list by CVE id. `None`: it did not arrive.
    pub kev: Option<BTreeMap<String, KevInfo>>,
    pub sources: Vec<SourceStatus>,
}

/// One `cve` object of NVD.
///
/// The reader knows these fields too, and it drops them without the mark `extra`: `sourceIdentifier`,
/// `lastModified`, `references`, `weaknesses`, `cveTags`, `cisaVulnerabilityName`, `vendorComments`,
/// `evaluatorComment`, `evaluatorSolution`, `evaluatorImpact`, each description that is not English,
/// and each part of `metrics` that is not one of the two scores. No rule reads them, and none of them
/// states a version range in a field. Each other field that is not below sets `extra`.
///
/// A tag of `cveTags` changes no value. So a `disputed` CVE counts as each other CVE: the dispute is
/// about the defect, not about the versions, and it is no proof of "not affected".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CveRecord {
    pub id: String,
    /// `vulnStatus`.
    pub status: String,
    pub summary: String,
    pub published: Option<String>,
    /// The score with the type `Primary` of NVD.
    pub cvss_nvd_primary: Option<f32>,
    pub cvss_cna: Option<f32>,
    /// The `cisa*` fields of the NVD record.
    pub kev: Option<KevInfo>,
    pub configurations: Vec<NvdConfig>,
    /// The CNA `affected` items.
    pub cna: Vec<CnaItem>,
    pub extra: bool,
}

impl CveRecord {
    /// The parts that one judgement reads. The memory and the time of a check grow with them.
    pub(crate) fn parts(&self) -> usize {
        let nodes = self.configurations.iter().flat_map(|config| &config.nodes);
        let nvd: usize = nodes.map(|node| 1 + node.cpe_match.len()).sum();
        let cna: usize = self.cna.iter().map(|item| 1 + item.versions.len() + item.cpes.len()).sum();
        1 + self.configurations.len() + nvd + cna
    }

    /// Each text that a rule reads is within [`MAX_TEXT_BYTES`]. No rule reads the summary.
    pub(crate) fn has_short_texts(&self) -> bool {
        let is_short = |text: &str| text.len() <= MAX_TEXT_BYTES;
        let are_short = |texts: &[&Option<String>]| texts.iter().all(|text| text.as_deref().is_none_or(is_short));
        let nodes = || self.configurations.iter().flat_map(|config| &config.nodes);
        let versions = || self.cna.iter().flat_map(|item| &item.versions);
        is_short(&self.id)
            && is_short(&self.status)
            && self.configurations.iter().all(|config| are_short(&[&config.operator]))
            && nodes().all(|node| are_short(&[&node.operator]))
            && nodes()
                .flat_map(|node| &node.cpe_match)
                .all(|m| is_short(&m.criteria) && are_short(&[&m.start_including, &m.start_excluding, &m.end_including, &m.end_excluding]))
            && self.cna.iter().all(|item| are_short(&[&item.vendor, &item.product, &item.default_status]))
            && self.cna.iter().flat_map(|item| &item.cpes).all(|text| is_short(text))
            && versions()
                .all(|v| is_short(&v.version) && is_short(&v.status) && are_short(&[&v.version_type, &v.less_than, &v.less_than_or_equal]))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NvdConfig {
    pub nodes: Vec<NvdNode>,
    pub operator: Option<String>,
    pub negate: Option<bool>,
    pub extra: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NvdNode {
    pub operator: Option<String>,
    pub negate: Option<bool>,
    pub cpe_match: Vec<CpeMatch>,
    pub extra: bool,
}

/// The reader also knows `matchCriteriaId`; it does not keep it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CpeMatch {
    pub vulnerable: bool,
    pub criteria: String,
    pub start_including: Option<String>,
    pub start_excluding: Option<String>,
    pub end_including: Option<String>,
    pub end_excluding: Option<String>,
    pub extra: bool,
}

/// The reader also knows `modules`; it does not keep it. `platforms` is a field that it does not know.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CnaItem {
    pub vendor: Option<String>,
    pub product: Option<String>,
    pub default_status: Option<String>,
    pub versions: Vec<CnaVersion>,
    pub cpes: Vec<String>,
    pub extra: bool,
}

/// An entry with `changes` has the mark `extra`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CnaVersion {
    pub version: String,
    pub status: String,
    pub version_type: Option<String>,
    pub less_than: Option<String>,
    pub less_than_or_equal: Option<String>,
    pub extra: bool,
}
