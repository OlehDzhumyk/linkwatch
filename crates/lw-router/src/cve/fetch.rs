//! The requests R1 to R3 at the same time, under one deadline (spec §7.1).

use super::nvd::Page;
use super::request::{KEV_URL, MAX_PAGES, PAGE_SIZE, Query, can_be_empty};
use super::{MAX_KEV_BYTES, https_get, kev};
use crate::vuln::limits::{MAX_PARTS, MAX_RECORDS};
use crate::vuln::products::ProductId;
use crate::vuln::records::{CveRecord, RecordSet};
use crate::vuln::types::{KevInfo, SourceStatus};
use chrono::{DateTime, Utc};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::time::Duration;
use tokio::time::{Instant, timeout_at};

/// One deadline for all requests of a check: a person waits for the answer (spec §7.1). The browser
/// waits 50 s.
pub(super) const DEADLINE: Duration = Duration::from_secs(40);
/// One page of 2000 records. The largest real answer had 0.9 MB (E2).
const MAX_NVD_PAGE_BYTES: usize = 8 * 1024 * 1024;

pub(super) fn deadline_from_now() -> Instant {
    Instant::now() + DEADLINE
}

/// How the requests leave this host. The tests have one without a network.
pub(super) trait Transport: Sync {
    /// The status code and the body. The error goes into a note, so it must hold no part of the
    /// path of the URL and no header.
    fn get(&self, url: &str, headers: &[(&str, &str)], max_bytes: usize) -> impl Future<Output = anyhow::Result<(u16, Vec<u8>)>> + Send;
}

pub(super) struct Https;

impl Transport for Https {
    async fn get(&self, url: &str, headers: &[(&str, &str)], max_bytes: usize) -> anyhow::Result<(u16, Vec<u8>)> {
        https_get(url, headers, DEADLINE, max_bytes).await
    }
}

/// What both NVD queries gave.
pub(super) struct NvdFetch {
    /// Without the CISA list.
    pub set: RecordSet,
    /// What went wrong, for the journal.
    pub notes: Vec<String>,
}

/// R1 and R2 at the same time, merged by CVE id.
pub(super) async fn fetch_nvd(
    net: &impl Transport,
    product: &ProductId,
    key: Option<&str>,
    deadline: Instant,
    now: DateTime<Utc>,
) -> NvdFetch {
    let key = key.filter(|key| !key.is_empty());
    let usable_key = key.filter(|key| key.bytes().all(|b| b.is_ascii_graphic()));
    let run = |query| run_query(net, product, query, usable_key, deadline, now);
    let (cpe, mut keyword) = tokio::join!(run(Query::Cpe), run(Query::Keyword));
    let mut notes: Vec<String> = [cpe.note, keyword.note].into_iter().flatten().collect();
    if usable_key != key {
        notes.push("nvd_api_key is not used: it has a character that a header cannot hold".to_string());
    }

    let mut merged = cpe.records;
    let mut differs = false;
    for (id, record) in keyword.records {
        match merged.entry(id) {
            Entry::Vacant(place) => {
                place.insert(record);
            }
            // NVD changed the record between the two queries. We cannot tell which one is right, so
            // the second query is not whole: the check is incomplete and says "Retry".
            Entry::Occupied(first) if *first.get() != record => differs = true,
            Entry::Occupied(_) => {}
        }
    }
    if differs {
        keyword.status.ok = false;
        notes.push(format!("{}: a record differs from the one of the other query", Query::Keyword.label()));
    }
    if merged.len() > MAX_RECORDS || merged.values().map(CveRecord::parts).sum::<usize>() > MAX_PARTS {
        notes.push(format!("NVD: more than {MAX_RECORDS} records or {MAX_PARTS} parts of them for one product"));
    }
    let set = RecordSet {
        product: product.clone(),
        records: merged.into_values().collect(),
        kev: None,
        sources: vec![cpe.status, keyword.status],
    };
    NvdFetch { set, notes }
}

/// The records of one query.
struct Answer {
    records: BTreeMap<String, CveRecord>,
    status: SourceStatus,
    note: Option<String>,
}

async fn run_query(
    net: &impl Transport,
    product: &ProductId,
    query: Query,
    key: Option<&str>,
    deadline: Instant,
    now: DateTime<Utc>,
) -> Answer {
    let headers: Vec<(&str, &str)> = key.map(|key| ("apiKey", key)).into_iter().collect();
    let mut records = BTreeMap::new();
    let mut total: Option<u32> = None;
    let mut entries = 0;
    let mut problem = None;
    for page in 0..MAX_PAGES {
        let answer = get_page(net, &query.url(product, page), &headers, deadline).await;
        let answer = match answer {
            Ok(answer) => answer,
            Err(error) => {
                problem = Some(error);
                break;
            }
        };
        if total.is_some_and(|before| before != answer.total) {
            problem = Some("the number of records changed between two pages".to_string());
        }
        total = total.max(Some(answer.total));
        entries += answer.entries;
        records.extend(answer.records.into_iter().map(|record| (record.id.clone(), record)));
        if answer.total <= (page + 1) * PAGE_SIZE {
            break;
        }
    }
    let received = u32::try_from(records.len()).unwrap_or(u32::MAX);
    let is_empty = total == Some(0) && entries == 0;
    let problem = problem.or_else(|| {
        // Each entry of the list, each record that we read and the total must be the same number.
        let each_fits = entries == received && Some(received) == total;
        let text = match (each_fits, is_empty && !can_be_empty(product)) {
            (false, _) => "the answer does not have each record that it counts",
            (true, true) => "the answer is empty, and NVD has records for this product",
            (true, false) => return None,
        };
        Some(text.to_string())
    });
    let ok = problem.is_none();
    // A wrong empty answer brought nothing, so it has no date.
    let as_of = total.filter(|_| ok || !is_empty).map(|_| now);
    let status = SourceStatus { source: query.source(), ok, as_of, received, total: total.unwrap_or(0) };
    Answer { records, status, note: problem.map(|problem| format!("{}: {problem}", query.label())) }
}

async fn get_page(net: &impl Transport, url: &str, headers: &[(&str, &str)], deadline: Instant) -> Result<Page, String> {
    let body = get(net, url, headers, MAX_NVD_PAGE_BYTES, deadline).await?;
    read_aside(move || Page::read(&body)).await
}

/// R3. The error is the text for the journal.
pub(super) async fn fetch_kev(net: &impl Transport, deadline: Instant) -> Result<BTreeMap<String, KevInfo>, String> {
    let list = async {
        let body = get(net, KEV_URL, &[], MAX_KEV_BYTES, deadline).await?;
        read_aside(move || kev::read_feed(&body)).await
    };
    list.await.map_err(|error: String| format!("CISA list: {error}"))
}

/// The body of an answer with the code 200 that arrived before the deadline.
async fn get(net: &impl Transport, url: &str, headers: &[(&str, &str)], max_bytes: usize, deadline: Instant) -> Result<Vec<u8>, String> {
    match timeout_at(deadline, net.get(url, headers, max_bytes)).await {
        Err(_) => Err(format!("no whole answer in {} s", DEADLINE.as_secs())),
        Ok(Err(error)) => Err(format!("{error:#}")),
        Ok(Ok((200, body))) => Ok(body),
        Ok(Ok((code, _))) => Err(format!("HTTP {code}")),
    }
}

/// Reads a large answer away from the async threads: the service measures on them each second.
async fn read_aside<T: Send + 'static>(read: impl FnOnce() -> Option<T> + Send + 'static) -> Result<T, String> {
    let answer = tokio::task::spawn_blocking(read).await.ok().flatten();
    answer.ok_or_else(|| "the answer is not readable".to_string())
}

#[cfg(test)]
mod tests;
