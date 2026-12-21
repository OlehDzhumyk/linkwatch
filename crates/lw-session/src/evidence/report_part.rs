//! The report part of the evidence entries and the `report` trigger (ADR 0018 D2 rules 2 and 4).
//! After the summary of a day is written, the summary job matches each `not_made` entry of that
//! match day to one incident of the summary, and names the incidents that no bundle overlaps. It
//! reads the summary and the index; it runs no second analysis. lw-store stores the result.
//!
//! The incidents are the `outages[]` of the daily summary (ADR 0013 D6): the incidents that start
//! on the day, with the report's verdict, attribution and confidence.

use crate::model::daily_summary::DailyOutage;
use crate::model::{DailyRead, DailySummary, EvidenceEntry, EvidenceKind, ReportPart, ReportState};
use crate::store::evidence::{self as ev, ReportFill, Trigger};
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use lw_core::analyze::attribution::Attribution;
use lw_core::marks::limits::MARK_NEAR_S;
use std::path::{Path, PathBuf};

/// A live onset this long before the report start still belongs to that incident: the window of a
/// bundle starts 120 s before its onset, and the live onset never comes before the first bad tick.
const OPEN_ONSET_BEFORE_S: i64 = 120;

fn overlap(a: (DateTime<Utc>, DateTime<Utc>), b: (DateTime<Utc>, DateTime<Utc>)) -> TimeDelta {
    (a.1.min(b.1) - a.0.max(b.0)).max(TimeDelta::zero())
}

/// The incident of one entry (D2 rule 4). `outage`, `report`: the largest time overlap with the
/// window among the incidents that share a path name; on a tie the earliest start. `mark`: the
/// incident that holds the mark time, else the nearest within `MARK_NEAR_S`, else none.
pub fn match_entry<'a>(e: &EvidenceEntry, outages: &'a [DailyOutage]) -> Option<&'a DailyOutage> {
    if e.kind == EvidenceKind::Mark {
        let dist = |o: &DailyOutage| {
            if e.onset < o.start { o.start - e.onset } else { (e.onset - o.end).max(TimeDelta::zero()) }
        };
        return outages.iter().filter(|o| dist(o) <= TimeDelta::seconds(MARK_NEAR_S)).min_by_key(|o| (dist(o), o.start));
    }
    outages
        .iter()
        .filter(|o| o.paths.iter().any(|p| e.paths.contains(p)))
        .map(|o| (overlap((o.start, o.end), (e.from, e.to)), o))
        .filter(|(d, _)| *d > TimeDelta::zero())
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.start.cmp(&a.1.start)))
        .map(|(_, o)| o)
}

/// The stored part of an incident. `blinds`: the names of the summary (task 0432); empty for a
/// summary written before them.
fn part(o: &DailyOutage) -> ReportPart {
    ReportPart {
        verdict: o.verdict,
        attribution: o.attribution.clone(),
        confidence: o.confidence.clone(),
        blinds: o.blinds.clone(),
        incident_start: o.start,
    }
}

/// `network_caused` from the report attribution (D2 rule 3), by the one rule of `Attribution`:
/// network-caused `true`, observer `false`, else (inconclusive, a newer code) absent.
fn caused(attribution: &str) -> Option<bool> {
    let a: Attribution = serde_json::from_value(serde_json::Value::String(attribution.to_owned())).ok()?;
    if a.is_network_caused() {
        Some(true)
    } else if a.is_observer() {
        Some(false)
    } else {
        None
    }
}

/// The fills of the `not_made` entries whose match day is the summary day.
pub fn fills(s: &DailySummary, entries: &[EvidenceEntry]) -> Vec<ReportFill> {
    entries
        .iter()
        .filter(|e| e.report_state == ReportState::NotMade && e.onset.date_naive() == s.day)
        .map(|e| {
            let o = match_entry(e, &s.outages);
            ReportFill { key: e.key.clone(), part: o.map(part), network_caused: o.and_then(|o| caused(&o.attribution)) }
        })
        .collect()
}

/// The incidents of the summary that get a `report` trigger (D2 rule 2): no bundle window
/// overlaps them, and they are not still open at job time. Open: cut at the day end, and the
/// live onset (`open`) or the onset of a head file is from 120 s before the incident start to
/// the end of the day. The live trigger writes that one later.
pub fn report_candidates<'a>(
    s: &'a DailySummary,
    entries: &[EvidenceEntry],
    heads: &[DateTime<Utc>],
    open: Option<DateTime<Utc>>,
) -> Vec<&'a DailyOutage> {
    let day_end = (s.day + TimeDelta::days(1)).and_hms_opt(0, 0, 0).unwrap_or_default().and_utc();
    s.outages
        .iter()
        .filter(|o| !entries.iter().any(|e| overlap((o.start, o.end), (e.from, e.to)) > TimeDelta::zero()))
        .filter(|o| {
            let holds = |t: &DateTime<Utc>| *t >= o.start - TimeDelta::seconds(OPEN_ONSET_BEFORE_S) && *t <= day_end;
            !(o.cut_at_end && (open.iter().any(holds) || heads.iter().any(holds)))
        })
        .collect()
}

/// The trigger of a report incident: the window of an `outage`.
fn trigger(o: &DailyOutage) -> Trigger {
    Trigger {
        kind: EvidenceKind::Report,
        onset: o.start,
        end: o.end,
        paths: o.paths.clone(),
        network_caused: caused(&o.attribution),
        live: None,
    }
}

/// After the summary of `day` is written in `dir`: stores the report parts and gives the `report`
/// triggers. `open`: the onset of the open incident of the live session (None for another
/// session). A session without a summary of the day gives nothing.
pub fn after_summary(dir: &Path, day: NaiveDate, open: Option<DateTime<Utc>>) -> std::io::Result<Vec<Trigger>> {
    let Some(s) = read_summary(dir, day) else { return Ok(Vec::new()) };
    let entries = ev::entries(dir);
    ev::set_report_parts(dir, &fills(&s, &entries))?;
    Ok(report_candidates(&s, &entries, &ev::head_onsets(dir), open).into_iter().map(trigger).collect())
}

/// The summary of `day` in `dir`, when this build reads it.
fn read_summary(dir: &Path, day: NaiveDate) -> Option<DailySummary> {
    let bytes = std::fs::read(crate::daily::path(dir, day)).ok()?;
    match DailySummary::from_json(&bytes) {
        DailyRead::Read(s) => Some(*s),
        _ => None,
    }
}

/// The parts of the `not_made` `report` entries, from the summary that named their incidents (D2
/// rule 2): it is on disk, so the part needs no second analysis of the day (review 0428 r1 f1,
/// AGENTS rule 2). Reads the index and the small summary files; writes only when it fills a part.
fn fill_report_entries(dir: &Path) -> std::io::Result<()> {
    let report: Vec<EvidenceEntry> =
        ev::entries(dir).into_iter().filter(|e| e.kind == EvidenceKind::Report && e.report_state == ReportState::NotMade).collect();
    let mut days: Vec<NaiveDate> = report.iter().map(|e| e.onset.date_naive()).collect();
    days.sort_unstable();
    days.dedup();
    for s in days.into_iter().filter_map(|d| read_summary(dir, d)) {
        ev::set_report_parts(dir, &fills(&s, &report))?;
    }
    Ok(())
}

/// The late days to summarize once more (D2 rule 4): the match days of `not_made` entries before
/// `today` while a day file of that day exists, in every session. A day with a summary of a newer
/// format is left out: this build must not write over it. A `report` entry first takes its part
/// from the summary of its day, so it queues no second analysis.
pub fn late_jobs(data_dir: &Path, today: NaiveDate) -> Vec<(PathBuf, NaiveDate)> {
    let mut out = Vec::new();
    for (dir, _) in crate::store::read::sessions(data_dir) {
        if let Err(e) = fill_report_entries(&dir) {
            tracing::warn!(dir = %crate::store::session_id::journal_dir(&dir), error = %crate::store::session_id::journal_error(&dir.join(crate::store::META_FILE), &e), "evidence: cannot store the report parts of the report entries");
        }
        let files = crate::store::list_stream_files(&dir).unwrap_or_default();
        let ours = |d: &NaiveDate| match std::fs::read(crate::daily::path(&dir, *d)) {
            Ok(b) => !matches!(DailySummary::from_json(&b), DailyRead::Newer(_)), // a newer summary is kept
            Err(_) => true,
        };
        for d in ev::late_days(&dir).into_iter().filter(|d| *d < today && files.iter().any(|f| f.day == *d) && ours(d)) {
            out.push((dir.clone(), d));
        }
    }
    out
}

#[cfg(test)]
#[path = "report_part_tests.rs"]
mod tests;
