//! The incidents of the escalation rule, kept per data dir and UTC day (review 0432 r1 f2). The
//! web asks on every `GET /api/level`; the incidents change only when a daily summary is written
//! (once a day, or a catch-up day). So one read pass of the daily files serves the whole day, until
//! the run writes a new summary ([`summary_written`]). The paths, the level and the accepted codes
//! are not kept: a change of the level shows at the next request.

use chrono::{DateTime, NaiveDate, Utc};
use lw_core::advisor::escalate::PastIncident;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// The most data dirs kept at one time (one in a real process; tests use more).
const MAX_ENTRIES: usize = 8;

/// Counts the daily summaries the run wrote in this process.
static WRITES: AtomicU64 = AtomicU64::new(0);
static KEPT: Kept = Kept::new();

/// The run calls this after it writes a daily summary: the next request reads the files again.
pub fn summary_written() {
    WRITES.fetch_add(1, Ordering::Relaxed);
}

/// The incidents of `data_dir` at `now`, read by `read` at most once per UTC day and summary write.
pub(super) fn incidents(data_dir: &Path, now: DateTime<Utc>, read: impl FnOnce() -> Vec<PastIncident>) -> Vec<PastIncident> {
    KEPT.get(Key { dir: data_dir.to_path_buf(), day: now.date_naive(), writes: WRITES.load(Ordering::Relaxed) }, read)
}

#[derive(Clone, PartialEq, Eq)]
struct Key {
    dir: PathBuf,
    day: NaiveDate,
    writes: u64,
}

struct Kept(Mutex<Vec<(Key, Vec<PastIncident>)>>);

impl Kept {
    const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    fn get(&self, key: Key, read: impl FnOnce() -> Vec<PastIncident>) -> Vec<PastIncident> {
        let mut kept = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, v)) = kept.iter().find(|(k, _)| *k == key) {
            return v.clone();
        }
        // An entry of another day, or of an older summary count, is never asked again.
        kept.retain(|(k, _)| k.day == key.day && k.writes == key.writes);
        if kept.len() >= MAX_ENTRIES {
            kept.clear();
        }
        let v = read();
        kept.push((key, v.clone()));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn key(dir: &str, day: u32, writes: u64) -> Key {
        Key { dir: PathBuf::from(dir), day: NaiveDate::from_ymd_opt(2026, 3, day).unwrap_or_default(), writes }
    }

    /// Two requests on the same day read the daily files once; a new day, a new summary or another
    /// data dir reads them again.
    #[test]
    fn one_read_pass_per_day_and_summary_write() {
        let kept = Kept::new();
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            Vec::new()
        };
        kept.get(key("/a", 2, 0), read);
        kept.get(key("/a", 2, 0), read);
        assert_eq!(reads.get(), 1, "the second request of the day reads no file");
        kept.get(key("/a", 3, 0), read);
        assert_eq!(reads.get(), 2, "a new UTC day reads again");
        kept.get(key("/a", 3, 1), read);
        assert_eq!(reads.get(), 3, "a new daily summary reads again");
        kept.get(key("/b", 3, 1), read);
        kept.get(key("/a", 3, 1), read);
        assert_eq!(reads.get(), 4, "another data dir has its own entry");
    }
}
