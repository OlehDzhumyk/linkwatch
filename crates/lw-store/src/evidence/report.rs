//! The report part of the index entries (ADR 0018 D2 rule 4) and the facts the summary job needs
//! for the `report` trigger (D2 rule 2). lw-store stores the values it gets: the match rule is in
//! the session service (`lw_session::evidence::report_part`).

use super::head::HEAD_SUFFIX;
use super::index;
use crate::model::{EvidenceEntry, EvidenceIndex, EvidenceRead, ReportPart, ReportState};
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use std::io;
use std::path::Path;

/// The result of the match of one entry.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportFill {
    pub key: String,
    /// `None`: the report lists no incident at this time (`no_incident`).
    pub part: Option<ReportPart>,
    /// From the report attribution (network `true`, observer `false`, else absent); with a part only.
    /// Without a part the entry drops the live value too: the report has no incident to blame
    /// (task 0489).
    pub network_caused: Option<bool>,
}

/// Stores the report parts: `report_state` becomes `made` or `no_incident` (then `network_caused`
/// is cleared). Only an entry that is
/// still `not_made` changes (a later run never overwrites a part). No index, no write.
pub fn set_report_parts(session_dir: &Path, fills: &[ReportFill]) -> io::Result<()> {
    if fills.is_empty() {
        return Ok(());
    }
    index::update(session_dir, |i| apply(i, fills)).map(drop)
}

fn apply(idx: &mut EvidenceIndex, fills: &[ReportFill]) {
    for f in fills {
        let Some(e) = idx.entries.iter_mut().find(|e| e.key == f.key && e.report_state == ReportState::NotMade) else { continue };
        match &f.part {
            Some(p) => {
                (e.report, e.report_state) = (Some(p.clone()), ReportState::Made);
                e.network_caused = f.network_caused;
            }
            None => (e.report_state, e.network_caused) = (ReportState::NoIncident, None),
        }
    }
}

/// The entries of the index; empty when there is none, it is broken or newer.
pub fn entries(session_dir: &Path) -> Vec<EvidenceEntry> {
    match super::read_index(session_dir) {
        Ok(EvidenceRead::Read(i)) => i.entries,
        _ => Vec::new(),
    }
}

/// The match days (UTC day of `onset`) of the `not_made` entries, oldest first: the summary job
/// runs once more for such a day while its day files exist (late entries, D2 rule 4).
pub fn late_days(session_dir: &Path) -> Vec<NaiveDate> {
    let mut days: Vec<NaiveDate> =
        entries(session_dir).iter().filter(|e| e.report_state == ReportState::NotMade).map(|e| e.onset.date_naive()).collect();
    days.sort_unstable();
    days.dedup();
    days
}

/// The onsets of the head files (`<key>.head.json.gz`, ADR 0018 D4 rule 3): incidents that are
/// open, or were open when a run stopped. Read from the key, not from the file.
pub fn head_onsets(session_dir: &Path) -> Vec<DateTime<Utc>> {
    let Ok(rd) = std::fs::read_dir(index::dir_of(session_dir)) else { return Vec::new() };
    rd.flatten().filter_map(|f| onset_of_head(&f.file_name().to_string_lossy())).collect()
}

fn onset_of_head(name: &str) -> Option<DateTime<Utc>> {
    let key = name.strip_suffix(HEAD_SUFFIX)?;
    let time = key.split('-').nth(1)?;
    NaiveDateTime::parse_from_str(time, "%Y%m%dT%H%M%SZ").ok().map(|t| t.and_utc())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_file_name_gives_its_onset() {
        let t = onset_of_head("outage-20260301T235900Z-2.head.json.gz").unwrap();
        assert_eq!(t.to_rfc3339(), "2026-03-01T23:59:00+00:00");
        assert_eq!(onset_of_head("outage-20260301T235900Z.json.gz"), None, "a bundle is no head file");
    }
}
