//! The records for one check: from a file, from the network, or both (spec §7.2 to §7.4).

use super::fetch::{Https, NvdFetch, Transport, deadline_from_now, fetch_kev, fetch_nvd};
use super::kev::KevList;
use super::saved::{BUNDLE_FILE, KEV_FILE, OTHER_PRODUCT, RECORDS_FILE, Store};
use crate::vuln::limits::DATA_MAX_AGE_DAYS;
use crate::vuln::products::ProductId;
use crate::vuln::records::RecordSet;
use crate::vuln::types::{KevInfo, Source, SourceStatus};
use crate::vuln::verdict::{is_complete, is_fresh, record_sources};
use chrono::{DateTime, TimeDelta, Utc};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// Saved data of this age needs no new request (spec §7.2). NVD changes a record some hours after a
/// report, and a person who clicks again on the same day must not load it again.
const FRESH_HOURS: i64 = 24;

/// The records for one check, and how they came.
#[derive(Debug, Clone)]
pub struct Gathered {
    /// For [`crate::vuln::assess`]. Its sources tell if the records are complete, and of which day.
    pub data: RecordSet,
    /// `false`: no request left this host.
    pub requested: bool,
    /// What went wrong, for the journal: the source or the file, and the error. A note never holds
    /// the product, the model, the firmware or the key.
    pub notes: Vec<String>,
}

/// The saved records when they are fresh, else a fetch. Only a complete fetch is saved. When no NVD
/// query gave a record, the newest saved records or the bundle stand in with their own date. A part of
/// an answer gets each saved record that it does not have: a found CVE stays found.
pub async fn online_records(data_dir: &Path, product: &ProductId, nvd_key: Option<&str>, now: DateTime<Utc>) -> Gathered {
    gather(&Https, data_dir, product, nvd_key, now).await
}

/// The newest saved records or the bundle. No request.
pub async fn offline_records(data_dir: &Path, product: &ProductId, now: DateTime<Utc>) -> Gathered {
    let local = Local::load(data_dir, product, now).await;
    let mut data = local.best.unwrap_or_else(|| nothing(product));
    let own_date = kev_status(&data).filter(|status| status.ok).and_then(|status| status.as_of);
    if let Some(list) = local.kev.filter(|list| list.as_of <= now && Some(list.as_of) > own_date) {
        set_kev(&mut data, &list);
    }
    Gathered { data, requested: false, notes: local.notes }
}

/// Only a fetch, for a bundle: it reads and writes no file.
pub async fn fetch_records(product: &ProductId, nvd_key: Option<&str>, now: DateTime<Utc>) -> Gathered {
    fetch_only(&Https, product, nvd_key, now).await
}

async fn fetch_only(net: &impl Transport, product: &ProductId, nvd_key: Option<&str>, now: DateTime<Utc>) -> Gathered {
    let deadline = deadline_from_now();
    let (nvd, kev) = tokio::join!(fetch_nvd(net, product, nvd_key, deadline, now), fetch_kev(net, deadline));
    let NvdFetch { set: mut data, mut notes } = nvd;
    match kev {
        Ok(entries) => set_kev(&mut data, &KevList { as_of: now, entries }),
        Err(note) => {
            no_kev(&mut data);
            notes.push(note);
        }
    }
    Gathered { data, requested: true, notes }
}

pub(super) async fn gather(
    net: &impl Transport,
    data_dir: &Path,
    product: &ProductId,
    nvd_key: Option<&str>,
    now: DateTime<Utc>,
) -> Gathered {
    let Local { best, kev: saved_kev, mut notes } = Local::load(data_dir, product, now).await;
    let day = TimeDelta::hours(FRESH_HOURS);
    let is_of_today = |date: Option<DateTime<Utc>>| date.is_some_and(|date| date <= now && now - date <= day);
    let saved_kev = saved_kev.filter(|list| is_of_today(Some(list.as_of)));
    let needs_nvd = !best.as_ref().is_some_and(|set| is_usable(set) && is_fresh(&set.sources, now, day));
    let has_own_kev = !needs_nvd && best.as_ref().and_then(kev_status).is_some_and(|status| status.ok && is_of_today(status.as_of));
    let needs_kev = saved_kev.is_none() && !has_own_kev;

    let deadline = deadline_from_now();
    let nvd = async { if needs_nvd { Some(fetch_nvd(net, product, nvd_key, deadline, now).await) } else { None } };
    let kev = async { if needs_kev { Some(fetch_kev(net, deadline).await) } else { None } };
    let (nvd, kev) = tokio::join!(nvd, kev);

    let is_new = nvd.is_some();
    let (mut data, stands_in) = choose(nvd, best, product, &mut notes);
    let mut new_kev = None;
    match kev {
        Some(Ok(entries)) => {
            let list = KevList { as_of: now, entries };
            set_kev(&mut data, &list);
            new_kev = Some(list);
        }
        Some(Err(note)) => {
            notes.push(note);
            // Old records keep the list of their own day.
            if !stands_in {
                no_kev(&mut data);
            }
        }
        None => {
            if let Some(list) = &saved_kev {
                set_kev(&mut data, list);
            }
        }
    }
    let new_records = (is_new && !stands_in && is_usable(&data)).then(|| data.clone());
    notes.extend(save(data_dir, new_records, new_kev).await);
    Gathered { data, requested: needs_nvd || needs_kev, notes }
}

/// The records to use, and `true` when old records stand in for a fetch that gave nothing.
fn choose(nvd: Option<NvdFetch>, best: Option<RecordSet>, product: &ProductId, notes: &mut Vec<String>) -> (RecordSet, bool) {
    let Some(NvdFetch { set, notes: problems }) = nvd else {
        return (best.unwrap_or_else(|| nothing(product)), false);
    };
    notes.extend(problems);
    if is_complete(&set) && set.records.is_empty() {
        notes.push("NVD: no records for this query".to_string());
    }
    // Two whole answers without a record bring nothing either.
    let is_nothing = |source: &SourceStatus| source.as_of.is_none() || (source.ok && source.total == 0);
    let nothing_arrived = record_sources(&set.sources).all(is_nothing);
    match best {
        Some(best) if nothing_arrived => (best, true),
        Some(best) if !is_complete(&set) => (with_saved(set, best), false),
        _ => (set, false),
    }
}

/// A part of an answer, and each saved record that it does not have (spec §4.5: a found CVE stays
/// found). The sources stay those of the part, so the result is incomplete and is not saved.
fn with_saved(mut part: RecordSet, saved: RecordSet) -> RecordSet {
    let ids: HashSet<String> = part.records.iter().map(|record| record.id.clone()).collect();
    part.records.extend(saved.records.into_iter().filter(|record| !ids.contains(&record.id)));
    part
}

/// Complete, and not empty: each product of the table has records.
fn is_usable(set: &RecordSet) -> bool {
    is_complete(set) && !set.records.is_empty()
}

/// What the files of this host have for the product.
struct Local {
    best: Option<RecordSet>,
    kev: Option<KevList>,
    notes: Vec<String>,
}

impl Local {
    /// The file work runs away from the async threads: the service measures on them each second.
    async fn load(data_dir: &Path, product: &ProductId, now: DateTime<Utc>) -> Self {
        let (store, product) = (Store::new(data_dir), product.clone());
        let read = tokio::task::spawn_blocking(move || Self::read(&store, &product, now));
        read.await.unwrap_or_else(|_| Self { best: None, kev: None, notes: vec!["the saved files: the read stopped".to_string()] })
    }

    fn read(store: &Store, product: &ProductId, now: DateTime<Utc>) -> Self {
        let mut notes = Vec::new();
        let saved = readable(RECORDS_FILE, store.records(), &mut notes).filter(|set| set.product == *product);
        let bundle = readable(BUNDLE_FILE, store.bundle(), &mut notes).filter(|set| {
            // A person copied it here, so tell why it is not in use. A fetch replaces the other file.
            let is_ours = set.product == *product;
            if !is_ours {
                notes.push(format!("{BUNDLE_FILE}: {OTHER_PRODUCT}"));
            }
            is_ours
        });
        let kev = readable(KEV_FILE, store.kev(), &mut notes);
        let late = |name, set: &Option<RecordSet>| set.as_ref().is_some_and(|set| is_of_the_future(set, now)).then_some(name);
        let late_kev = kev.as_ref().is_some_and(|list| list.as_of > now).then_some(KEV_FILE);
        let late: Vec<&str> = [late(RECORDS_FILE, &saved), late(BUNDLE_FILE, &bundle), late_kev].into_iter().flatten().collect();
        if late.is_empty() {
            return Self { best: saved.into_iter().chain(bundle).max_by_key(|set| rank(set, now)), kev, notes };
        }
        notes.extend(late.iter().map(|name| format!("{name}: its date is after the clock of this host")));
        // The list goes into the set: alone, it would take the place of the CISA data of the two files.
        Self { best: without_dates(saved, bundle, kev), kev: None, notes }
    }
}

/// The clock is wrong, so we do not know the age of any file, and no file is "the newest". A CVE of
/// each file counts, and for a CVE in both the content of the later day. The dates go away: the
/// result is old (`data_old`), never green, and an online check requests new records.
fn without_dates(saved: Option<RecordSet>, bundle: Option<RecordSet>, list: Option<KevList>) -> Option<RecordSet> {
    let last_day = |set: &RecordSet| record_sources(&set.sources).filter_map(|source| source.as_of).max();
    let mut sets: Vec<RecordSet> = saved.into_iter().chain(bundle).collect();
    sets.sort_by_key(last_day);
    let mut set = sets.pop()?;
    if let Some(older) = sets.pop() {
        let (kev, status) = (older.kev.clone(), kev_status(&older).cloned());
        let own: BTreeMap<String, KevInfo> =
            older.records.iter().filter_map(|record| Some((record.id.clone(), record.kev.clone()?))).collect();
        set = with_saved(set, older);
        add_kev(&mut set, &own);
        kev.iter().for_each(|entries| add_kev(&mut set, entries));
        if let (None, Some(kev), Some(status)) = (&set.kev, kev, status) {
            put_kev(&mut set, Some(kev), status);
        }
    }
    if let Some(list) = list {
        add_kev(&mut set, &list.entries);
        if set.kev.is_none() {
            set_kev(&mut set, &list);
        }
    }
    forget_dates(&mut set);
    Some(set)
}

fn is_of_the_future(set: &RecordSet, now: DateTime<Utc>) -> bool {
    record_sources(&set.sources).any(|source| source.as_of.is_some_and(|date| date > now))
}

/// Records without a date are old (`data_old`), and an online check requests new ones.
fn forget_dates(set: &mut RecordSet) {
    set.sources.iter_mut().filter(|status| status.source != Source::Kev).for_each(|status| status.as_of = None);
}

/// The best set is complete, then not old, then of the newest day. No date is after `now` here: see
/// [`without_dates`].
fn rank(set: &RecordSet, now: DateTime<Utc>) -> (bool, bool, Option<DateTime<Utc>>) {
    let oldest = record_sources(&set.sources).map(|source| source.as_of).min().flatten();
    (is_usable(set), is_fresh(&set.sources, now, TimeDelta::days(DATA_MAX_AGE_DAYS)), oldest)
}

/// A file that we cannot read counts as absent, with a note.
fn readable<T>(name: &str, got: anyhow::Result<Option<T>>, notes: &mut Vec<String>) -> Option<T> {
    got.unwrap_or_else(|error| {
        notes.push(format!("{name}: {error:#}"));
        None
    })
}

/// Saves what is new. A problem gives a note, and the check goes on.
async fn save(data_dir: &Path, records: Option<RecordSet>, kev: Option<KevList>) -> Vec<String> {
    if records.is_none() && kev.is_none() {
        return Vec::new();
    }
    let store = Store::new(data_dir);
    let write = tokio::task::spawn_blocking(move || {
        let records = records.map(|set| (RECORDS_FILE, store.save_records(&set)));
        let kev = kev.map(|list| (KEV_FILE, store.save_kev(&list)));
        let failed = [records, kev].into_iter().flatten().filter_map(|(name, result)| Some((name, result.err()?)));
        failed.map(|(name, error)| format!("{name}: not saved: {error:#}")).collect()
    });
    write.await.unwrap_or_else(|_| vec!["the saved files: the write stopped".to_string()])
}

fn kev_status(set: &RecordSet) -> Option<&SourceStatus> {
    set.sources.iter().find(|status| status.source == Source::Kev)
}

/// Puts the entries of our records into the set. The counts are those of the whole list.
fn set_kev(set: &mut RecordSet, list: &KevList) {
    let ours: BTreeMap<String, KevInfo> =
        set.records.iter().filter_map(|record| Some((record.id.clone(), list.entries.get(&record.id)?.clone()))).collect();
    let count = u32::try_from(list.entries.len()).unwrap_or(u32::MAX);
    put_kev(set, Some(ours), SourceStatus { source: Source::Kev, ok: true, as_of: Some(list.as_of), received: count, total: count });
}

/// Gives an entry to each record that has none. The entries of the list of the set come before them.
fn add_kev(set: &mut RecordSet, entries: &BTreeMap<String, KevInfo>) {
    for record in set.records.iter_mut().filter(|record| record.kev.is_none()) {
        record.kev = entries.get(&record.id).cloned();
    }
}

/// The list did not arrive: "used in attacks" was not checked.
fn no_kev(set: &mut RecordSet) {
    put_kev(set, None, SourceStatus { source: Source::Kev, ok: false, as_of: None, received: 0, total: 0 });
}

fn put_kev(set: &mut RecordSet, kev: Option<BTreeMap<String, KevInfo>>, status: SourceStatus) {
    set.sources.retain(|source| source.source != Source::Kev);
    set.sources.push(status);
    set.kev = kev;
}

fn nothing(product: &ProductId) -> RecordSet {
    RecordSet { product: product.clone(), records: Vec::new(), kev: None, sources: Vec::new() }
}

#[cfg(test)]
mod tests;
