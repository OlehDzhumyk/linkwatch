//! The file side of a retention pass: list the day files of every session of the data dir
//! (entries and lengths only, never content, ADR 0013 D2 rule 6), claim the plain files of a day
//! before it goes, and unlink it.

use super::plan::Day;
use crate::claim::{Claim, claim};
use crate::limits::GZ_RATIO_EST;
use crate::{StreamFile, list_stream_files, sync_dir};
use chrono::NaiveDate;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The day files of the data dir.
pub(crate) struct Listing {
    pub days: Vec<Day>,
    /// The files of each entry of `days`, same index.
    pub files: Vec<Vec<PathBuf>>,
    pub other_bytes: u64,
}

impl Listing {
    pub(crate) fn newest(&self) -> Option<NaiveDate> {
        self.days.iter().map(|d| d.day).max()
    }

    /// The newest day of `session`.
    pub(crate) fn newest_of(&self, session: &str) -> Option<NaiveDate> {
        self.days.iter().filter(|d| d.session == session).map(|d| d.day).max()
    }
}

fn len(p: &Path) -> u64 {
    fs::metadata(p).map_or(0, |m| m.len())
}

/// Lists every session dir of `data_dir`. A dir that cannot be read is skipped (nothing of it
/// is deleted).
pub(crate) fn list(data_dir: &Path) -> Listing {
    let mut out = Listing { days: Vec::new(), files: Vec::new(), other_bytes: 0 };
    let Ok(entries) = fs::read_dir(data_dir) else {
        return out;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        if !is_dir {
            out.other_bytes += len(&e.path());
            continue;
        }
        if name.starts_with('.') {
            continue;
        }
        let Ok(files) = list_stream_files(&e.path()) else {
            continue;
        };
        out.other_bytes += other_files(&e.path(), &files);
        let mut by_day: BTreeMap<NaiveDate, Vec<StreamFile>> = BTreeMap::new();
        for f in files {
            by_day.entry(f.day).or_default().push(f);
        }
        let Some(&last) = by_day.keys().next_back() else {
            continue;
        };
        for (day, fs) in by_day {
            let (mut disk, mut budget) = (0, 0);
            for f in &fs {
                let n = len(&f.path);
                disk += n;
                budget += if f.gz { n } else { n / GZ_RATIO_EST };
            }
            out.days.push(Day { session: name.clone(), day, disk, budget, claimed: false, session_last: last });
            out.files.push(fs.into_iter().map(|f| f.path).collect());
        }
    }
    out
}

/// Bytes of the files of a session dir that are not day files.
fn other_files(dir: &Path, days: &[StreamFile]) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let total: u64 = entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).map(|e| len(&e.path())).sum();
    total.saturating_sub(days.iter().map(|f| len(&f.path)).sum())
}

/// Claims every plain file of a day (a running compression holds its claim). `None`: one is held
/// or gone, the day stays in this pass. The claims are held until the day is unlinked.
pub(crate) fn claim_day(files: &[PathBuf]) -> Option<Vec<Claim>> {
    let mut held = Vec::new();
    for p in files.iter().filter(|p| p.extension().is_some_and(|e| e == "jsonl")) {
        match claim(p) {
            Ok(Some(c)) => held.push(c),
            // Held, or compressed since the listing (its .gz may be new): the next pass sees the
            // day as it is, so a day is never half deleted.
            Ok(None) | Err(_) => return None,
        }
    }
    Some(held)
}

/// Unlinks the files of one day; returns the bytes removed. A file already gone counts 0.
pub(crate) fn unlink_day(files: &[PathBuf]) -> u64 {
    let mut freed = 0;
    for p in files {
        let n = len(p);
        match fs::remove_file(p) {
            Ok(()) => freed += n,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                tracing::warn!(path = %crate::session_id::journal_path(p), error = %crate::session_id::journal_error(p, &e), "retention: cannot delete day file")
            }
        }
    }
    if let Some(dir) = files.first().and_then(|p| p.parent()) {
        sync_dir(dir);
    }
    freed
}
