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
use std::path::{Path, PathBuf};

// Task 0427 part b: the JSON of the readers and the layer per path.
mod body;
mod layers;
// Task 0427 part a2: the report part and the `report` trigger of the summary job.
pub mod report_part;
// Task 0428: the marks of a session and the lookup at each.
#[cfg(test)]
mod log_tests;
pub mod marks;
#[cfg(test)]
mod marks_tests;
pub use body::{EvidenceEntryBody, EvidenceLayerBody, EvidenceListBody, EvidenceReportBody, EvidenceViewBody};
pub use layers::{PathLayer, path_layers};
pub use store::evidence::valid_key;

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

    /// The code in JSON; a surface translates it.
    pub const fn code(self) -> &'static str {
        match self {
            ReportNote::Made => "made",
            ReportNote::NotMadeYet => "not_made_yet",
            ReportNote::NotSummarized => "not_summarized",
            ReportNote::NoIncident => "no_incident",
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
    Ok(Some(EvidenceView { bundle: bundle_file(session_dir, key), item }))
}

/// Every entry of the session with its bundle file, oldest first. An index of a newer format gives
/// none.
pub fn views(session_dir: &Path) -> io::Result<Vec<EvidenceView>> {
    views_where(session_dir, |_| true)
}

/// The entries that `keep` holds, with their bundle files, oldest first. Only these files are
/// opened (a pack opens the bundles of its listed incidents only, ADR 0018 D6).
pub fn views_where(session_dir: &Path, keep: impl Fn(&EvidenceEntry) -> bool) -> io::Result<Vec<EvidenceView>> {
    let EvidenceList::Read(items) = list(session_dir)? else { return Ok(Vec::new()) };
    Ok(items
        .into_iter()
        .filter(|i| keep(&i.entry))
        .map(|item| EvidenceView { bundle: bundle_file(session_dir, &item.entry.key), item })
        .collect())
}

/// The file of `key`. A file that cannot be opened is skipped as `Malformed` with a log line, so
/// one bad file never fails a list or a pack (review 0427b r1 f3).
fn bundle_file(session_dir: &Path, key: &str) -> BundleFile {
    match store::evidence::read_bundle(session_dir, key) {
        Ok(None) => BundleFile::Missing,
        Ok(Some(EvidenceRead::Read(b))) => BundleFile::Read(Box::new(b)),
        Ok(Some(EvidenceRead::Newer(v))) => BundleFile::Newer(v),
        Ok(Some(EvidenceRead::Malformed)) => BundleFile::Malformed,
        Err(e) => {
            tracing::warn!(key, error = %e, "evidence bundle not readable: skipped");
            BundleFile::Malformed
        }
    }
}

/// What [`mark_read`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marked {
    Written,
    /// `evidence/read/` is not there and the caller may not make it (ADR 0018 D1 rule 3: a CLI
    /// never creates the dirs): nothing written.
    NoDir,
    /// The view has no bundle that was read: nothing to mark.
    NoBundle,
}

/// Writes the `read/<key>` mark of a bundle that was read (ADR 0018 D6 rule 2). Callers: the CLI,
/// the pack of a person with data-dir access, and the web for an `Owner` request only.
/// `make_dirs`: the service may make `evidence/read/` (an older session); a CLI may not.
pub fn mark_read(session_dir: &Path, view: &EvidenceView, make_dirs: bool) -> io::Result<Marked> {
    if !matches!(view.bundle, BundleFile::Read(_)) {
        return Ok(Marked::NoBundle);
    }
    let dir_there = session_dir.join(store::evidence::EVIDENCE_DIR).join(store::evidence::READ_DIR).is_dir();
    if !dir_there && !make_dirs {
        return Ok(Marked::NoDir);
    }
    store::evidence::mark_read(session_dir, &view.item.entry.key)?;
    Ok(Marked::Written)
}

/// The session dir that a reader names (`crate::session_path`). `None` when it is no session (no
/// `meta.json`).
pub fn session_dir(data_dir: &Path, name: &str) -> Option<PathBuf> {
    let dir = crate::session_path(data_dir, name);
    dir.join(store::META_FILE).is_file().then_some(dir)
}

/// The bundles of a support pack, by session dir (ADR 0018 D6).
#[derive(Debug, Default)]
pub struct PackViews(Vec<(PathBuf, EvidenceView)>);

impl PackViews {
    /// The entries of each dir that `listed` holds (the listed incidents of the pack), with their
    /// files. A session whose index cannot be read gives none and a log line: the pack goes on.
    pub fn load(dirs: &[PathBuf], listed: impl Fn(&EvidenceEntry) -> bool) -> Self {
        let mut out = Vec::new();
        for d in dirs {
            match views_where(d, &listed) {
                Ok(vs) => out.extend(vs.into_iter().map(|v| (d.clone(), v))),
                Err(e) => {
                    tracing::warn!(session = %store::session_id::journal_dir(d), error = %store::session_id::journal_error(&d.join(store::META_FILE), &e), "evidence index not readable: no bundles of this session")
                }
            }
        }
        Self(out)
    }

    /// The views, for `PackEvidence`.
    pub fn views(&self) -> Vec<EvidenceView> {
        self.0.iter().map(|(_, v)| v.clone()).collect()
    }

    /// Marks each read bundle as read (an `admin` pack, after it is built; ADR 0018 D6 rule 2).
    /// Returns a note per mark not written; a failed mark never fails the pack.
    pub fn mark_read(&self, make_dirs: bool) -> Vec<String> {
        let mut notes = Vec::new();
        for (d, v) in &self.0 {
            let key = &v.item.entry.key;
            match mark_read(d, v, make_dirs) {
                Ok(Marked::Written | Marked::NoBundle) => {}
                Ok(Marked::NoDir) => notes.push(format!("read mark of {key} not written: the session has no evidence/read dir")),
                Err(e) => notes.push(format!("read mark of {key} not written: {e}")),
            }
        }
        notes
    }
}

#[cfg(test)]
#[path = "evidence_tests.rs"]
mod tests;
