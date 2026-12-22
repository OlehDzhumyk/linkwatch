//! Result types of the CVE check (spec §5). They hold codes and values, no sentences.
//!
//! No API type uses them yet, so they have no `ts(export)`: task 0620 adds it.

use super::products::ProductId;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The release channel of RouterOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Stable,
    LongTerm,
    Testing,
}

impl Channel {
    /// The word that RouterOS prints after its version.
    pub(super) fn from_printed(word: &str) -> Option<Self> {
        match word {
            "stable" => Some(Self::Stable),
            "long-term" => Some(Self::LongTerm),
            "testing" => Some(Self::Testing),
            _ => None,
        }
    }
}

/// The router as the owner or a login answer names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRef {
    pub product: ProductId,
    pub firmware: Option<String>,
    /// The channel that the owner picked. RouterOS can also print it in `firmware`.
    pub channel: Option<Channel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Applicability {
    Affected,
    NotAffected,
    Unknown,
}

/// Why a CVE has its [`Applicability`] (spec §4.4). A reason explains a value, it never makes one.
///
/// The declaration order of the reasons of "unknown" is the order of the spec table: when more than
/// one applies, the first one is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasonCode {
    // Affected.
    InRange,
    ExactMatch,
    // Affected or not affected.
    CnaRange,
    // Not affected.
    FixedIn,
    /// Weaker than `FixedIn`: NVD states the last affected version, not a fix.
    AboveLastListed,
    BelowRange,
    // Unknown.
    FirmwareUnknown,
    FirmwareUnparsed,
    SourcesDisagree,
    ChannelDiffers,
    ChannelUnknown,
    ListIncomplete,
    HardwareUnmatched,
    MixedProducts,
    BuildUnknown,
    PreRelease,
    /// The firmware is above each range of the CNA, and the CNA does not say what that means.
    CnaSilent,
    NotAnalysed,
    OtherProduct,
    NotRead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CvssSource {
    NvdPrimary,
    Cna,
}

/// CISA lists the CVE as used in attacks. This raises the priority; it never makes a CVE apply.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KevInfo {
    pub added: Option<String>,
    pub due: Option<String>,
    pub required_action: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CveFinding {
    pub id: String,
    pub applies: Applicability,
    pub reason: ReasonCode,
    /// The end of the range that decided, when this CVE does not affect that version. `None` also
    /// beside the reason `fixed_in`, when the data does not prove it: then show `evidence`.
    pub fixed_in: Option<String>,
    /// The end of the range that decided, when the data names only the last affected version. It is
    /// no fix: say "NVD lists versions up to ...".
    pub last_listed: Option<String>,
    pub cvss: Option<f32>,
    pub cvss_source: Option<CvssSource>,
    pub kev: Option<KevInfo>,
    pub summary: String,
    pub published: Option<String>,
    /// What the sources state for this product, for example `NVD: >=6.34 <6.49.7`.
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CveVerdict {
    ActNow,
    UpdateSoon,
    CannotTell,
    /// The only green verdict. Only a complete check with zero unknown CVEs gives it.
    NoKnownAffecting,
}

/// Why the check cannot say "no known CVE". The declaration order is the order of the spec table (§4.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    ProductUnsupported,
    ProductAmbiguous,
    FirmwareUnknown,
    FirmwareUnparsed,
    NoData,
    DataIncomplete,
    NothingChecked,
    DataOld,
    UnknownLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    NvdCpe,
    NvdKeyword,
    Kev,
    /// The records of both NVD queries, from a file.
    Bundle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceStatus {
    pub source: Source,
    /// `false`: the answer is not whole, or a part of it does not fit the rest.
    pub ok: bool,
    /// The time of the fetch, never the time of a file copy. `None`: nothing arrived, or the clock of
    /// this host is wrong.
    pub as_of: Option<DateTime<Utc>>,
    /// Records that arrived **and** parsed. A record that did not parse is not in this number.
    pub received: u32,
    /// The number of records that the source has for the query.
    pub total: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CveCounts {
    pub affected: u32,
    /// Those of `affected` that are used in attacks.
    pub affected_kev: u32,
    pub not_affected: u32,
    pub unknown: u32,
}

/// The next step when a CVE affects the firmware (spec §4.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixAdvice {
    Update {
        version: String,
        /// The first number changes: read the upgrade notes first.
        new_major: bool,
        /// CVEs that could not be checked for `version`.
        unknown: u32,
        /// CVEs that affect the firmware now, and the data does not confirm that `version` fixes them.
        unconfirmed: Vec<String>,
        /// The data does not say if the vendor offers `version` for this channel or hardware.
        check_offered: bool,
    },
    /// No version passed the rules: install the newest one of the vendor and check again.
    NewestOfVendor,
}

/// What this check cannot see. Each assessment has all of them, and each surface always shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitCode {
    NvdOnly,
    /// Packages and the kernel.
    ComponentsNotChecked,
    /// A CVE that NVD did not analyse and that does not name the product.
    KeywordCanMiss,
    /// NVD can list one device under two product names.
    OtherNames,
    /// A CVE can need a service that is off.
    ConfigNotChecked,
    /// NVD states a range, and we cannot read the text of the vendor record. The two can differ.
    CnaTextNotRead,
}

impl LimitCode {
    pub const ALL: [Self; 6] =
        [Self::NvdOnly, Self::ComponentsNotChecked, Self::KeywordCanMiss, Self::OtherNames, Self::ConfigNotChecked, Self::CnaTextNotRead];
}

/// The answer of one check. `non_exhaustive`: another crate reads it but cannot build one, so no
/// surface makes a green result by hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CveAssessment {
    pub assessed_at: DateTime<Utc>,
    pub device: Option<DeviceRef>,
    /// Only `verdict.rs` sets it. Another crate reads it with [`CveAssessment::verdict`].
    pub(super) verdict: CveVerdict,
    /// All causes that apply, in the order of the spec. They also stand beside an affected CVE.
    pub causes: Vec<Cause>,
    pub advice: Option<FixAdvice>,
    pub counts: CveCounts,
    pub items: Vec<CveFinding>,
    pub sources: Vec<SourceStatus>,
    /// `false`: the KEV feed did not answer, so "used in attacks" was not checked for each CVE.
    pub kev_checked: bool,
    pub limits: Vec<LimitCode>,
}

impl CveAssessment {
    pub fn verdict(&self) -> CveVerdict {
        self.verdict
    }
}
