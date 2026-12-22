//! Which version to advise (spec §4.6).

use super::applies::{Target, fixed_versions, value};
use super::limits::MAX_ADVICE_STEPS;
use super::products::ProductId;
use super::records::CveRecord;
use super::types::{Applicability, Channel, FixAdvice, ReasonCode};
use super::version::{Firmware, Version};
use std::cmp::Ordering;
use std::collections::HashSet;

/// The lowest version that passes for **all** records. `affecting` holds the ids that affect the
/// firmware now. `None`: nothing affects it, so there is nothing to advise.
pub(super) fn advise(records: &[&CveRecord], target: &Target, affecting: &HashSet<&str>) -> Option<FixAdvice> {
    advise_within(MAX_ADVICE_STEPS, records, target, affecting)
}

/// `steps`: how many version entries the search can read. A search that stops there names no version.
fn advise_within(steps: usize, records: &[&CveRecord], target: &Target, affecting: &HashSet<&str>) -> Option<FixAdvice> {
    let firmware = target.firmware.clone().ok().filter(|_| !affecting.is_empty())?;
    let check_offered = matches!(target.product, ProductId::Archer(_)) || firmware.channel == Some(Channel::LongTerm);
    let tries = steps / records.iter().map(|record| entries(record)).sum::<usize>().max(1);
    for candidate in candidates(records, target, &firmware).into_iter().take(tries) {
        if let Some((unknown, unconfirmed)) = check(records, target, &candidate, affecting) {
            let new_major = candidate.version.major() != firmware.version.major();
            let version = candidate.version.text().to_string();
            return Some(FixAdvice::Update { version, new_major, unknown, unconfirmed, check_offered });
        }
    }
    Some(FixAdvice::NewestOfVendor)
}

/// The version entries that one judgement of this record reads.
fn entries(record: &CveRecord) -> usize {
    let nvd: usize = record.configurations.iter().flat_map(|config| &config.nodes).map(|node| node.cpe_match.len()).sum();
    let cna: usize = record.cna.iter().map(|item| item.versions.len()).sum();
    1 + nvd + cna
}

/// Each version that a record names as fixed, above the firmware, lowest first. Only a plain release
/// (spec §4.3) is a candidate: no pre-release, and no version at all on the testing channel.
fn candidates(records: &[&CveRecord], target: &Target, firmware: &Firmware) -> Vec<Firmware> {
    let above = |v: &Version| v.compare(&firmware.version) == Some(Ordering::Greater);
    let mut versions: Vec<_> = records.iter().flat_map(|r| fixed_versions(r, target)).filter(above).collect();
    versions.sort_by_key(Version::sort_key);
    versions.dedup_by_key(|v| v.sort_key());
    versions.into_iter().map(|v| firmware.with_version(v)).filter(|candidate| candidate.plain_release).collect()
}

/// The number of unknown CVEs of this candidate, and those that affect the firmware now. `None`:
/// the candidate is affected, or an unknown CVE that affects the firmware now can affect it too.
fn check(records: &[&CveRecord], target: &Target, candidate: &Firmware, affecting: &HashSet<&str>) -> Option<(u32, Vec<String>)> {
    let (mut unknown, mut unconfirmed) = (0, Vec::new());
    for record in records {
        let (applies, reason) = value(record, target, candidate);
        match applies {
            Applicability::Affected => return None,
            Applicability::NotAffected => {}
            Applicability::Unknown => {
                unknown += 1;
                if affecting.contains(record.id.as_str()) {
                    // Above each range that the CNA states, and the CNA does not say more: the advice names the CVE.
                    if reason != ReasonCode::CnaSilent {
                        return None;
                    }
                    unconfirmed.push(record.id.clone());
                }
            }
        }
    }
    Some((unknown, unconfirmed))
}

#[cfg(test)]
mod tests;
