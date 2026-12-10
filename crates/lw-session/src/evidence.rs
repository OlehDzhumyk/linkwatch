//! The one loader of the evidence bundles (ADR 0018 D6): `EvidenceView` = index entry + bundle.
//! The web, the CLI and the support pack read bundles only through it (task 0427 part b).
//!
//! It derives the report state that no writer stores (D2 rule 5): `not_made` with no day file of
//! the match day left is "not summarized". A file of a higher `v` is "newer bundle format": the
//! reader skips it and says so.

use crate::model::{EvidenceBundle, EvidenceEntry, EvidenceRead, ReportState};
use crate::store;
use std::collections::BTreeSet;
use std::io;
use std::path::Path;

/// The words of a file of a newer format (ADR 0018 D1 rule 4).
pub const NEWER_FORMAT: &str = "newer bundle format";

/// The state of the report part of an entry, as a reader shows it (ADR 0018 D2 rule 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportNote {
    /// The summary job filled the report part.
    Made,
    /// `not_made` and a day file of the match day is there: the next summary run fills it.
    NotMadeYet,
    /// `not_made` and no day file of the match day is left: derived, no writer stores it.
    NotSummarized,
    /// `no_incident`: the report lists no incident at this time.
    NoIncident,
}

impl ReportNote {
    /// The English words; a surface shows them with the live verdict of the bundle.
    pub const fn text(self) -> &'static str {
        match self {
            ReportNote::Made => "report part made",
            ReportNote::NotMadeYet => "report part not made yet (the next summary run fills it)",
            ReportNote::NotSummarized => "the report part was not made while the data of the day was kept",
            ReportNote::NoIncident => "the report lists no incident at this time",
        }
    }
}

/// One index entry with what the reader derives.
#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceItem {
    pub entry: EvidenceEntry,
    /// A person read the bundle (`read/<key>`).
    pub read: bool,
    pub report: ReportNote,
}

/// The bundle file of an entry.
#[derive(Debug, Clone, PartialEq)]
pub enum BundleFile {
    Read(Box<EvidenceBundle>),
    /// A file of a newer format (its `v`): skipped, [`NEWER_FORMAT`].
    Newer(u32),
    /// Not there: the entry is `pending` or `not_written`, or the file is gone.
    Missing,
    Malformed,
}

/// One bundle: [`EvidenceItem`] and its file.
#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceView {
    pub item: EvidenceItem,
    pub bundle: BundleFile,
}

/// The list of a session, oldest first.
#[derive(Debug, Clone, PartialEq)]
pub enum EvidenceList {
    Read(Vec<EvidenceItem>),
    /// The index is of a newer format (its `v`): no entry is shown, [`NEWER_FORMAT`].
    Newer(u32),
}

/// The entries of the session in `session_dir`. A broken index is an empty list.
pub fn list(session_dir: &Path) -> io::Result<EvidenceList> {
    let idx = match store::evidence::read_index(session_dir)? {
        EvidenceRead::Read(i) => i,
        EvidenceRead::Newer(v) => return Ok(EvidenceList::Newer(v)),
        EvidenceRead::Malformed => return Ok(EvidenceList::Read(Vec::new())),
    };
    let days: BTreeSet<_> = store::list_stream_files(session_dir).unwrap_or_default().into_iter().map(|f| f.day).collect();
    let items = idx
        .entries
        .into_iter()
        .map(|entry| {
            let report = match entry.report_state {
                ReportState::Made => ReportNote::Made,
                ReportState::NoIncident => ReportNote::NoIncident,
                _ if days.contains(&entry.onset.date_naive()) => ReportNote::NotMadeYet,
                _ => ReportNote::NotSummarized,
            };
            EvidenceItem { read: store::evidence::is_read(session_dir, &entry.key), report, entry }
        })
        .collect();
    Ok(EvidenceList::Read(items))
}

/// One bundle by its key; `None` when the index has no such entry (or the index is newer).
pub fn one(session_dir: &Path, key: &str) -> io::Result<Option<EvidenceView>> {
    let EvidenceList::Read(items) = list(session_dir)? else { return Ok(None) };
    let Some(item) = items.into_iter().find(|i| i.entry.key == key) else { return Ok(None) };
    let bundle = match store::evidence::read_bundle(session_dir, key)? {
        None => BundleFile::Missing,
        Some(EvidenceRead::Read(b)) => BundleFile::Read(Box::new(b)),
        Some(EvidenceRead::Newer(v)) => BundleFile::Newer(v),
        Some(EvidenceRead::Malformed) => BundleFile::Malformed,
    };
    Ok(Some(EvidenceView { item, bundle }))
}

#[cfg(test)]
#[path = "evidence_tests.rs"]
mod tests;
