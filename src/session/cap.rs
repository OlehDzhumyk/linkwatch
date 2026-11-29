//! The line limit of [`super::load`] (`LoadOpts::max_lines`): a stream with more lines than the
//! limit is read from its newest lines, not its oldest.
//!
//! A long session shows what happens now. The oldest lines were the first to go, so a report that
//! was cut at the limit stopped at an old time and showed an old state as the current one.
//! The cut is made in whole day files, and inside the first day file that is read, by leaving out
//! its oldest lines. It is counted on raw lines, which costs one pass without JSON parsing.

use crate::model::Stream;
use crate::store::{self, read};
use chrono::NaiveDate;
use std::path::Path;

/// Where a stream with too many lines is cut.
pub(super) struct Cut {
    /// The first day file that is read.
    pub first_day: NaiveDate,
    /// Lines of that day to leave out, oldest first.
    pub skip: usize,
    /// All lines that are left out.
    pub dropped: usize,
}

/// The cut for `stream`, or `None` when it has at most `max` lines.
pub(super) fn plan(dir: &Path, stream: Stream, max: usize) -> Option<Cut> {
    let mut days: Vec<(NaiveDate, usize)> = Vec::new();
    for f in store::list_stream_files(dir).ok()?.into_iter().filter(|f| f.stream == stream) {
        let n = count_lines(&f.path, f.gz);
        match days.last_mut() {
            Some((d, total)) if *d == f.day => *total += n,
            _ => days.push((f.day, n)),
        }
    }
    let total: usize = days.iter().map(|d| d.1).sum();
    let dropped = total.checked_sub(max).filter(|d| *d > 0)?;
    let mut before = 0;
    for (first_day, n) in days {
        if dropped < before + n {
            return Some(Cut { first_day, skip: dropped - before, dropped });
        }
        before += n;
    }
    None
}

/// Lines in a stream file. An unreadable file counts as empty (the loader counts it as skipped).
fn count_lines(path: &Path, gz: bool) -> usize {
    let mut n = 0;
    let _ = read::read_range(path, gz, 0, false, |_| {
        n += 1;
        true
    });
    n
}
