//! The normalized CVE records. The NVD answers and the bundle both parse into them (task 0619).
//!
//! `extra` is the mark of a part that has a field that the reader does not know. The reader must
//! set it, and it stays in the saved file: a marked part proves nothing (spec §4.4). A reader that
//! drops an unknown field without this mark can give a false "not affected".
//! The texts stay as the source wrote them; `applies.rs` parses them.

use super::products::ProductId;
use super::types::{KevInfo, SourceStatus};
use chrono::{DateTime, Utc};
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

impl RecordSet {
    /// The age of the data is the age of its oldest record source. `None`: a source has no date.
    pub fn as_of(&self) -> Option<DateTime<Utc>> {
        let dates = self.record_sources().map(|s| s.as_of).collect::<Option<Vec<_>>>()?;
        dates.into_iter().min()
    }

    /// The sources of `records`: all but the CISA list.
    pub(super) fn record_sources(&self) -> impl Iterator<Item = &SourceStatus> {
        self.sources.iter().filter(|s| s.source != super::types::Source::Kev)
    }
}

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
