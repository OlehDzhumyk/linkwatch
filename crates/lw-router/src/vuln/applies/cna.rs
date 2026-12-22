//! The proofs from the `affected` data of the CNA: A2, A3 and N2 of the spec.

use super::cpe::Cpe;
use super::{AProof, Target, squash};
use crate::vuln::records::{CnaItem, CnaVersion, CveRecord};
use crate::vuln::types::ReasonCode;
use crate::vuln::version::{Bound, Firmware, Position, Range, Version};
use std::cmp::Ordering;

/// N2, a complete CNA range. Only [`prove_range`] makes it.
pub(super) struct RangeProof {
    upper: Option<Bound>,
}

impl RangeProof {
    pub fn into_upper(self) -> Option<Bound> {
        self.upper
    }
}

/// Words that mean "from the first version" as a lower bound, and nothing else.
const OPEN_LOWER: [&str; 3] = ["0", "*", "unspecified"];

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Affected,
    Unaffected,
}

impl Status {
    fn read(text: &str) -> Option<Self> {
        match text {
            "affected" => Some(Self::Affected),
            "unaffected" => Some(Self::Unaffected),
            _ => None,
        }
    }
}

enum Versions {
    Range(Range),
    Exact(Version),
}

/// One `versions` entry that is read completely (point 5 of N2, and a status that we know).
struct Entry {
    status: Status,
    versions: Versions,
}

impl Entry {
    fn read(v: &CnaVersion, target: &Target) -> Option<Self> {
        let status = Status::read(&v.status)?;
        let scheme = target.product.scheme();
        let (upper, inclusive) = match (&v.less_than, &v.less_than_or_equal) {
            (Some(text), None) => (Some(text), false),
            (None, Some(text)) => (Some(text), true),
            (None, None) => (None, false),
            (Some(_), Some(_)) => return None,
        };
        let type_is_read = match v.version_type.as_deref() {
            Some("custom" | "semver") => true,
            // The CVE format wants the type for a range. An exact version does not need it.
            None => upper.is_none(),
            Some(_) => false,
        };
        if v.extra || !type_is_read {
            return None;
        }
        let versions = match upper {
            None => Versions::Exact(Version::parse(scheme, &v.version)?),
            Some(upper) => {
                let lower = if OPEN_LOWER.contains(&v.version.as_str()) {
                    None
                } else {
                    Some(Bound { version: Version::parse(scheme, &v.version)?, inclusive: true })
                };
                Versions::Range(Range::new(lower, Bound { version: Version::parse(scheme, upper)?, inclusive })?)
            }
        };
        Some(Self { status, versions })
    }

    /// Where the firmware is, seen from this entry. `None`: a comparison has no result.
    fn position(&self, firmware: &Firmware) -> Option<Position> {
        match &self.versions {
            Versions::Range(range) => range.position(&firmware.version),
            Versions::Exact(version) => Some(match firmware.version.compare(version)? {
                Ordering::Less => Position::Below,
                Ordering::Equal => Position::Inside,
                Ordering::Greater => Position::Above,
            }),
        }
    }
}

/// Wide on purpose: a wrong hit can only stop a proof.
fn is_ours(item: &CnaItem, target: &Target) -> bool {
    let names = [&item.vendor, &item.product];
    let in_names = names.into_iter().flatten().map(|n| squash(n)).any(|n| target.our_words.iter().any(|w| n.contains(w)));
    in_names || item.cpes.iter().any(|text| Cpe::parse(text).is_none_or(|cpe| cpe.may_name_vendor(target.vendor)))
}

fn names_product(item: &CnaItem, target: &Target) -> bool {
    item.product.as_ref().is_some_and(|p| target.cna_names.iter().any(|name| p.eq_ignore_ascii_case(name)))
}

/// Points 1 and 2 of N2: the item is for our product, and we know each of its fields.
fn is_read(item: &CnaItem, target: &Target) -> bool {
    let our_system = |cpe: &Cpe| cpe.is("o", target.vendor, &target.cpe_product) && cpe.is_any_version() && cpe.is_any_after_version();
    names_product(item, target) && !item.extra && item.cpes.iter().all(|text| Cpe::parse(text).as_ref().is_some_and(our_system))
}

/// A2 or A3.
pub(super) fn prove_affected(record: &CveRecord, target: &Target, firmware: &Firmware) -> Option<AProof> {
    record.cna.iter().filter(|item| is_read(item, target)).find_map(|item| {
        let entries: Vec<_> = item.versions.iter().map(|v| Entry::read(v, target)).collect();
        listed_as_affected(&entries, firmware).or_else(|| affected_by_default(item, &entries, firmware))
    })
}

/// A2: an `affected` entry holds the firmware.
fn listed_as_affected(entries: &[Option<Entry>], firmware: &Firmware) -> Option<AProof> {
    let holds = |e: &&Entry| e.status == Status::Affected && e.position(firmware) == Some(Position::Inside);
    let upper = match &entries.iter().flatten().find(holds)?.versions {
        Versions::Range(range) => Some(range.upper().clone()),
        Versions::Exact(_) => None,
    };
    Some(AProof { reason: ReasonCode::CnaRange, upper })
}

/// A3: the default is `affected`, no entry holds the firmware, and no `unaffected` version is below it.
fn affected_by_default(item: &CnaItem, entries: &[Option<Entry>], firmware: &Firmware) -> Option<AProof> {
    let leaves_the_default = |entry: &Option<Entry>| {
        entry.as_ref().is_some_and(|e| match e.position(firmware) {
            Some(Position::Below) => true,
            Some(Position::Above) => e.status == Status::Affected,
            Some(Position::Inside) | None => false,
        })
    };
    let proved = item.default_status.as_deref() == Some("affected") && !entries.is_empty() && entries.iter().all(leaves_the_default);
    proved.then_some(AProof { reason: ReasonCode::CnaRange, upper: None })
}

/// What one item of ours says when no proof of "affected" holds.
enum ItemState {
    /// Points 1 to 6 of N2 hold. The ends of the ranges below the firmware.
    Outside {
        ends: Vec<Bound>,
        above_all: bool,
    },
    /// The item is read completely, the firmware is above each range, and the default status does not decide.
    Silent,
    Fails(ReasonCode),
}

/// N2. Call it only when no NVD configuration names our vendor.
///
/// `Err(CnaSilent)` has a use in the advice (spec §4.6), so it needs each item of ours to be silent
/// or to state a fix. Each other reason is only shown.
pub(super) fn prove_range(record: &CveRecord, target: &Target, firmware: &Firmware) -> Result<RangeProof, ReasonCode> {
    let no_data = if record.configurations.is_empty() { ReasonCode::NotAnalysed } else { ReasonCode::OtherProduct };
    let mut items = record.cna.iter().filter(|item| is_ours(item, target)).peekable();
    if items.peek().is_none() {
        return Err(no_data);
    }
    let (mut ends_below, mut reasons, mut silent, mut above_all) = (Vec::new(), Vec::new(), false, true);
    for item in items {
        match item_state(item, target, firmware) {
            ItemState::Outside { ends, above_all: above } => {
                ends_below.extend(ends);
                above_all &= above;
            }
            ItemState::Silent => silent = true,
            ItemState::Fails(reason) => reasons.push(reason),
        }
    }
    if !reasons.is_empty() || (silent && !above_all) {
        reasons.push(if record.configurations.is_empty() { ReasonCode::NotAnalysed } else { ReasonCode::NotRead });
    }
    if let Some(reason) = reasons.into_iter().min() {
        return Err(reason);
    }
    if silent {
        return Err(ReasonCode::CnaSilent);
    }
    if !firmware.plain_release {
        return Err(ReasonCode::PreRelease);
    }
    Ok(RangeProof { upper: super::nearest_end(ends_below) })
}

fn item_state(item: &CnaItem, target: &Target, firmware: &Firmware) -> ItemState {
    if !names_product(item, target) {
        return ItemState::Fails(ReasonCode::MixedProducts);
    }
    let entries: Option<Vec<Entry>> = item.versions.iter().map(|v| Entry::read(v, target)).collect();
    let Some(entries) = entries.filter(|_| is_read(item, target)) else {
        return ItemState::Fails(ReasonCode::NotRead);
    };
    let (mut ends, mut ranges, mut only_exact_unaffected) = (Vec::new(), 0, true);
    for entry in &entries {
        match (entry.status, &entry.versions) {
            (Status::Unaffected, Versions::Exact(_)) => {}
            (Status::Unaffected, Versions::Range(_)) => only_exact_unaffected = false,
            (Status::Affected, Versions::Exact(_)) => return ItemState::Fails(ReasonCode::ListIncomplete),
            (Status::Affected, Versions::Range(range)) => {
                ranges += 1;
                match range.position(&firmware.version) {
                    Some(Position::Above) => ends.push(range.upper().clone()),
                    Some(Position::Below) => {}
                    Some(Position::Inside) => return ItemState::Fails(ReasonCode::NotRead),
                    None => return ItemState::Fails(ReasonCode::BuildUnknown),
                }
            }
        }
    }
    let above_all = ranges == ends.len();
    match item.default_status.as_deref() {
        _ if ranges == 0 => ItemState::Fails(ReasonCode::NotRead),
        Some("unaffected") if only_exact_unaffected => ItemState::Outside { ends, above_all },
        _ if entries.iter().any(|e| e.position(firmware).is_none()) => ItemState::Fails(ReasonCode::BuildUnknown),
        None | Some("unknown" | "affected" | "unaffected") if above_all => ItemState::Silent,
        _ => ItemState::Fails(ReasonCode::NotRead),
    }
}

/// The items that name our product, also when we cannot read them.
fn our_versions<'a>(record: &'a CveRecord, target: &'a Target) -> impl Iterator<Item = &'a CnaVersion> {
    record.cna.iter().filter(|item| names_product(item, target)).flat_map(|item| &item.versions)
}

pub(super) fn fixed_texts<'a>(record: &'a CveRecord, target: &'a Target) -> impl Iterator<Item = &'a str> {
    our_versions(record, target).filter_map(|v| match Status::read(&v.status)? {
        Status::Affected => v.less_than.as_deref(),
        Status::Unaffected => Some(v.version.as_str()),
    })
}

/// For example `CNA: >=0 <7.24.2`.
pub(super) fn evidence<'a>(record: &'a CveRecord, target: &'a Target) -> impl Iterator<Item = String> + 'a {
    our_versions(record, target).map(|v| {
        let range = match (&v.less_than, &v.less_than_or_equal) {
            (Some(upper), _) => format!(">={} <{upper}", v.version),
            (None, Some(upper)) => format!(">={} <={upper}", v.version),
            (None, None) => v.version.clone(),
        };
        let status = if v.status == "affected" { String::new() } else { format!(" ({})", v.status) };
        format!("CNA: {range}{status}")
    })
}
