//! Does one CVE affect the firmware (spec §4.4)?
//!
//! Unknown is the default. "Affected" and "not affected" each need a proof of a closed list. The
//! types keep the list closed: [`Decision::NotAffected`] holds an [`NProof`], and only
//! `nvd::prove_range` and `cna::prove_range` can make one. A new case needs a new proof, never an
//! exception.

mod cna;
mod cpe;
mod nvd;

use super::products::ProductId;
use super::records::CveRecord;
use super::types::{Applicability, DeviceRef, ReasonCode};
use super::version::{Bound, Firmware, Version};

/// The product and the firmware of one check, prepared for many records.
pub(super) struct Target {
    pub product: ProductId,
    /// `Err`: why no proof is possible for any CVE.
    pub firmware: Result<Firmware, ReasonCode>,
    vendor: &'static str,
    cpe_product: String,
    hardware: Option<String>,
    cna_names: Vec<String>,
    /// The squashed words that make a CNA item ours.
    our_words: Vec<String>,
}

impl Target {
    pub fn new(device: &DeviceRef) -> Self {
        let firmware = match device.firmware.as_deref().map(str::trim) {
            None | Some("") => Err(ReasonCode::FirmwareUnknown),
            Some(text) => Firmware::parse(device.product.scheme(), text, device.channel).ok_or(ReasonCode::FirmwareUnparsed),
        };
        let cna_names = device.product.cna_names();
        let words = cna_names.iter().cloned().chain([device.product.cpe_vendor().to_string(), device.product.keyword()]);
        Self {
            firmware,
            vendor: device.product.cpe_vendor(),
            cpe_product: device.product.cpe_product(),
            hardware: device.product.hardware_cpe_product(),
            our_words: words.map(|w| squash(&w)).collect(),
            cna_names,
            product: device.product.clone(),
        }
    }
}

/// Letter case, `_`, `-`, spaces and escapes do not matter for the question "is this ours?".
fn squash(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '_' | '-' | '\\') && !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}

pub(super) struct Judged {
    pub applies: Applicability,
    pub reason: ReasonCode,
    /// The end of the range that decided, when this CVE does not affect that version.
    pub fixed_in: Option<String>,
    /// The end of the range that decided, when it is the last affected version.
    pub last_listed: Option<String>,
}

/// Why a CVE affects the firmware (A1 to A3 of the spec).
struct AProof {
    reason: ReasonCode,
    /// `None` for an exact version and for the default status of a CNA.
    upper: Option<Bound>,
}

/// Why a CVE does not affect the firmware (N1, N2). The fields of both types are private to their modules.
enum NProof {
    Nvd(nvd::RangeProof),
    Cna(cna::RangeProof),
}

enum Decision {
    Affected(AProof),
    NotAffected(NProof),
    Unknown(ReasonCode),
}

impl Decision {
    fn value(&self) -> (Applicability, ReasonCode) {
        match self {
            Self::Affected(proof) => (Applicability::Affected, proof.reason),
            Self::NotAffected(NProof::Nvd(proof)) => (Applicability::NotAffected, proof.reason()),
            Self::NotAffected(NProof::Cna(_)) => (Applicability::NotAffected, ReasonCode::CnaRange),
            Self::Unknown(reason) => (Applicability::Unknown, *reason),
        }
    }

    /// The end of the range that decided.
    fn into_upper(self) -> Option<Bound> {
        match self {
            Self::Affected(proof) => proof.upper,
            Self::NotAffected(NProof::Nvd(proof)) => proof.into_upper(),
            Self::NotAffected(NProof::Cna(proof)) => proof.into_upper(),
            Self::Unknown(_) => None,
        }
    }
}

/// The table "The value of one CVE" of the spec.
fn decide(record: &CveRecord, target: &Target, firmware: &Firmware) -> Decision {
    if record.extra {
        return Decision::Unknown(ReasonCode::NotRead);
    }
    if let Some(proof) = nvd::prove_affected(record, target, firmware) {
        return Decision::Affected(proof);
    }
    let not_affected = if nvd::names_vendor(record, target) {
        nvd::prove_range(record, target, firmware).map(NProof::Nvd)
    } else {
        cna::prove_range(record, target, firmware).map(NProof::Cna)
    };
    match (not_affected, cna::prove_affected(record, target, firmware)) {
        (Ok(NProof::Nvd(_)), Some(_)) => Decision::Unknown(ReasonCode::SourcesDisagree),
        (_, Some(proof)) => Decision::Affected(proof),
        (Ok(proof), None) => Decision::NotAffected(proof),
        (Err(reason), None) => Decision::Unknown(reason),
    }
}

/// The value of one CVE for `firmware`, which can be another one than that of `target`.
pub(super) fn value(record: &CveRecord, target: &Target, firmware: &Firmware) -> (Applicability, ReasonCode) {
    decide(record, target, firmware).value()
}

/// The value for the firmware of `target`, with the version to name beside it.
pub(super) fn judge(record: &CveRecord, target: &Target) -> Judged {
    let firmware = match &target.firmware {
        Ok(firmware) => firmware,
        Err(reason) => return Judged { applies: Applicability::Unknown, reason: *reason, fixed_in: None, last_listed: None },
    };
    let decision = decide(record, target, firmware);
    let (applies, reason) = decision.value();
    let (mut fixed_in, mut last_listed) = (None, None);
    if let Some(Bound { version, inclusive }) = decision.into_upper() {
        let text = version.text().to_string();
        if inclusive {
            last_listed = Some(text);
        // Another range or the other source can still hold the end of this range.
        } else if value(record, target, &firmware.with_version(version)).0 == Applicability::NotAffected {
            fixed_in = Some(text);
        }
    }
    Judged { applies, reason, fixed_in, last_listed }
}

/// What the sources state for this product, also when no rule could read it.
pub(super) fn evidence(record: &CveRecord, target: &Target) -> Vec<String> {
    nvd::evidence(record, target).chain(cna::evidence(record, target)).collect()
}

/// The versions that the record names as the first one without the defect.
pub(super) fn fixed_versions(record: &CveRecord, target: &Target) -> Vec<Version> {
    let scheme = target.product.scheme();
    nvd::fixed_texts(record, target).chain(cna::fixed_texts(record, target)).filter_map(|text| Version::parse(scheme, text)).collect()
}

/// Of the ranges that end below the firmware, the end that is nearest to it. With two equal ends
/// the inclusive one stays: "last listed" says less than "fixed in".
fn nearest_end(ends: Vec<Bound>) -> Option<Bound> {
    ends.into_iter().max_by_key(|end| (end.version.sort_key(), end.inclusive))
}

#[cfg(test)]
mod tests;
