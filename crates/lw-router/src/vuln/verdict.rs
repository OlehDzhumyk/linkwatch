//! The verdict for one router (spec §4.5), and the whole assessment.

use super::applies::{Target, evidence, judge};
use super::fix::advise;
use super::limits::{DATA_MAX_AGE_DAYS, MAX_PARTS, MAX_RECORDS};
use super::records::{CveRecord, RecordSet};
use super::types::{
    Applicability, Cause, CveAssessment, CveCounts, CveFinding, CveVerdict, CvssSource, DeviceRef, LimitCode, ReasonCode, Source,
    SourceStatus,
};
use chrono::{DateTime, TimeDelta, Utc};
use std::cmp::Reverse;
use std::collections::HashSet;

/// Decides for each record if it affects the router. `now` gives the age of the data.
pub fn assess(device: &DeviceRef, data: &RecordSet, now: DateTime<Utc>) -> CveAssessment {
    let target = Target::new(device);
    let is_for_product = data.product == device.product;
    let records: Vec<&CveRecord> = data.records.iter().filter(|r| is_for_product && r.status != "Rejected").collect();
    let mut items: Vec<CveFinding> = records.iter().map(|record| finding(record, &target, data)).collect();
    items.sort_by(|a, b| {
        urgency(a).cmp(&urgency(b)).then_with(|| b.cvss.unwrap_or(0.0).total_cmp(&a.cvss.unwrap_or(0.0))).then_with(|| a.id.cmp(&b.id))
    });
    let counts = count(&items);

    let mut causes: Vec<Cause> = target.firmware.as_ref().err().into_iter().filter_map(|reason| firmware_cause(*reason)).collect();
    causes.extend(data_causes(data, is_for_product, records.is_empty()));
    if counts.unknown > 0 {
        causes.push(Cause::UnknownLeft);
    }
    let affecting: HashSet<&str> = items.iter().filter(|i| i.applies == Applicability::Affected).map(|i| i.id.as_str()).collect();
    let advice = advise(&records, &target, &affecting);
    CveAssessment {
        assessed_at: now,
        device: Some(device.clone()),
        verdict: CveVerdict::CannotTell,
        causes,
        advice,
        counts,
        items,
        sources: data.sources.clone(),
        kev_checked: data.kev.is_some(),
        limits: LimitCode::ALL.to_vec(),
    }
    .read_at(now)
}

/// The answer when the product is not known (`ProductUnsupported` or `ProductAmbiguous`): no request is sent.
pub fn no_product(cause: Cause, now: DateTime<Utc>) -> CveAssessment {
    CveAssessment {
        assessed_at: now,
        device: None,
        verdict: CveVerdict::CannotTell,
        causes: vec![cause],
        advice: None,
        counts: CveCounts::default(),
        items: Vec::new(),
        sources: Vec::new(),
        kev_checked: false,
        limits: LimitCode::ALL.to_vec(),
    }
}

impl CveAssessment {
    /// The assessment as it is true at `now`. A saved green result gets old, so each read of a saved
    /// assessment must go through this function.
    pub fn read_at(mut self, now: DateTime<Utc>) -> Self {
        self.causes.retain(|c| *c != Cause::DataOld);
        // Without a product there was no request, so there is no data that can be old.
        if self.device.is_some() && !is_fresh(&self.sources, now, TimeDelta::days(DATA_MAX_AGE_DAYS)) {
            self.causes.push(Cause::DataOld);
            self.causes.sort_unstable();
        }
        self.verdict = verdict(self.counts, &self.causes);
        self
    }
}

fn verdict(counts: CveCounts, causes: &[Cause]) -> CveVerdict {
    if counts.affected_kev > 0 {
        return CveVerdict::ActNow;
    }
    if counts.affected > 0 {
        return CveVerdict::UpdateSoon;
    }
    match CompleteCheck::try_new(counts, causes) {
        Ok(check) => check.verdict(),
        Err(_) => CveVerdict::CannotTell,
    }
}

/// The only way to the green verdict: a check of at least one record, with no cause of doubt.
struct CompleteCheck(());

impl CompleteCheck {
    /// The counts are tested here too, so a cause that somebody forgets does not make a green result.
    fn try_new(counts: CveCounts, causes: &[Cause]) -> Result<Self, Cause> {
        match causes.first() {
            Some(cause) => Err(*cause),
            None if counts.unknown > 0 => Err(Cause::UnknownLeft),
            None if counts.not_affected == 0 => Err(Cause::NothingChecked),
            None => Ok(Self(())),
        }
    }

    fn verdict(&self) -> CveVerdict {
        CveVerdict::NoKnownAffecting
    }
}

fn firmware_cause(reason: ReasonCode) -> Option<Cause> {
    match reason {
        ReasonCode::FirmwareUnknown => Some(Cause::FirmwareUnknown),
        ReasonCode::FirmwareUnparsed => Some(Cause::FirmwareUnparsed),
        _ => None,
    }
}

/// The sources of the records: all but the CISA list.
pub(crate) fn record_sources(sources: &[SourceStatus]) -> impl Iterator<Item = &SourceStatus> {
    sources.iter().filter(|s| s.source != Source::Kev)
}

/// Each cause that the records themselves give (spec §4.5). Their age is in [`CveAssessment::read_at`].
fn data_causes(data: &RecordSet, is_for_product: bool, nothing_checked: bool) -> impl Iterator<Item = Cause> {
    let answered = record_sources(&data.sources).any(|s| s.ok);
    let causes = [
        (!is_for_product || (!answered && data.records.is_empty()), Cause::NoData),
        (!is_complete(data), Cause::DataIncomplete),
        (nothing_checked, Cause::NothingChecked),
    ];
    causes.into_iter().filter_map(|(applies, cause)| applies.then_some(cause))
}

/// Both NVD queries, or a bundle of them, gave each record that they have, and not more than we check.
pub(crate) fn is_complete(data: &RecordSet) -> bool {
    let has = |source| data.sources.iter().any(|s| s.source == source);
    let kept = data.records.len();
    let fits = kept <= MAX_RECORDS && data.records.iter().map(CveRecord::parts).sum::<usize>() <= MAX_PARTS;
    let each_is_whole = record_sources(&data.sources)
        .all(|s| s.ok && s.received == s.total && usize::try_from(s.received).is_ok_and(|received| received <= kept));
    each_is_whole && fits && (has(Source::Bundle) || (has(Source::NvdCpe) && has(Source::NvdKeyword)))
}

/// The age of the data is the age of the oldest source that answered, also when its answer is not
/// whole. No date, or a date after `now` (a wrong clock), is not fresh.
pub(crate) fn is_fresh(sources: &[SourceStatus], now: DateTime<Utc>, max_age: TimeDelta) -> bool {
    let mut answered = record_sources(sources).filter(|s| s.ok || s.as_of.is_some()).peekable();
    answered.peek().is_some() && answered.all(|s| s.as_of.is_some_and(|t| t <= now && now - t <= max_age))
}

fn finding(record: &CveRecord, target: &Target, data: &RecordSet) -> CveFinding {
    let judged = judge(record, target);
    let primary = record.cvss_nvd_primary.map(|score| (score, CvssSource::NvdPrimary));
    let cvss = primary.or_else(|| record.cvss_cna.map(|score| (score, CvssSource::Cna)));
    let listed = data.kev.as_ref().and_then(|kev| kev.get(&record.id));
    CveFinding {
        id: record.id.clone(),
        applies: judged.applies,
        reason: judged.reason,
        fixed_in: judged.fixed_in,
        last_listed: judged.last_listed,
        cvss: cvss.map(|(score, _)| score),
        cvss_source: cvss.map(|(_, source)| source),
        kev: listed.or(record.kev.as_ref()).cloned(),
        summary: record.summary.clone(),
        published: record.published.clone(),
        evidence: evidence(record, target),
    }
}

/// Affected and used in attacks, affected, unknown and used in attacks, unknown, not affected.
fn urgency(item: &CveFinding) -> (u8, Reverse<bool>) {
    let used_in_attacks = Reverse(item.kev.is_some());
    match item.applies {
        Applicability::Affected => (0, used_in_attacks),
        Applicability::Unknown => (1, used_in_attacks),
        Applicability::NotAffected => (2, Reverse(false)),
    }
}

fn count(items: &[CveFinding]) -> CveCounts {
    let mut counts = CveCounts::default();
    for item in items {
        match item.applies {
            Applicability::Affected => {
                counts.affected += 1;
                counts.affected_kev += u32::from(item.kev.is_some());
            }
            Applicability::NotAffected => counts.not_affected += 1,
            Applicability::Unknown => counts.unknown += 1,
        }
    }
    counts
}

#[cfg(test)]
mod tests;
