//! A line limit for readers of a stream: [`Capped`] reads a stream with more lines than the
//! limit from its newest lines, not its oldest. It serves [`super::load`] (`LoadOpts::max_lines`)
//! and the web endpoints that read session files (`/api/minutes`, `/api/sessions/{id}/events`).
//!
//! A long session shows what happens now. The oldest lines go first: a report that was cut at the
//! limit from the old end stopped at an old time and showed an old state as the current one.
//! The cut is made in whole day files, and inside the first day file that is read, by leaving out
//! its oldest lines.
//! It is counted on raw lines, which costs one pass without JSON parsing.

use crate::model::{Envelope, Stream};
use crate::store::{self, read};
use chrono::NaiveDate;
use std::path::Path;

/// Where a stream with too many lines is cut.
struct Cut {
    /// The first day file that is read.
    first_day: NaiveDate,
    /// Lines of that day to leave out, oldest first.
    skip: usize,
    /// All lines that are left out.
    dropped: usize,
}

/// The envelopes of one stream, without the oldest ones when there are more than `max`.
pub(crate) struct Capped {
    it: read::EnvelopeIter,
    left_out: usize,
    dropped: usize,
}

impl Capped {
    /// Reads `stream` in `dir`, from day `since` on when it is given, at most `max` lines
    /// (`None`: all of them). The newest lines are kept.
    pub(crate) fn open(dir: &Path, stream: Stream, max: Option<usize>, since: Option<NaiveDate>) -> Self {
        let cut = max.and_then(|m| plan(dir, stream, m, since));
        let it = match cut.as_ref().map(|c| c.first_day).or(since) {
            Some(day) => read::iter_since(dir, stream, day),
            None => read::iter(dir, stream),
        };
        Self { it, left_out: cut.as_ref().map_or(0, |c| c.skip), dropped: cut.map_or(0, |c| c.dropped) }
    }

    /// Lines left out at the old end (0 when the stream fits in the limit).
    pub(crate) fn dropped(&self) -> usize {
        self.dropped
    }

    /// Malformed lines and unreadable files skipped so far.
    pub(crate) fn skipped(&self) -> u64 {
        self.it.skipped()
    }
}

impl Iterator for Capped {
    type Item = Envelope;

    fn next(&mut self) -> Option<Envelope> {
        loop {
            let env = self.it.next()?;
            if self.left_out == 0 {
                return Some(env);
            }
            self.left_out -= 1;
        }
    }
}

/// The cut for `stream`, or `None` when it has at most `max` lines. Lines are counted raw, which
/// costs one pass without JSON parsing.
fn plan(dir: &Path, stream: Stream, max: usize, since: Option<NaiveDate>) -> Option<Cut> {
    let mut days: Vec<(NaiveDate, usize)> = Vec::new();
    for f in store::list_stream_files(dir).ok()?.into_iter().filter(|f| f.stream == stream && since.is_none_or(|d| f.day >= d)) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, lines: &[String]) {
        std::fs::write(dir.join(name), lines.join("\n") + "\n").unwrap();
    }

    fn event(seq: u64) -> String {
        format!(r#"{{"v":1,"run":"r","seq":{seq},"ts":"2026-01-15T10:00:{:02}.000Z","mono_ns":0,"type":"event","kind":"note","text":"n{seq}"}}"#, seq % 60)
    }

    fn seqs(c: Capped) -> Vec<u64> {
        c.map(|e| e.seq).collect()
    }

    #[test]
    fn the_cut_starts_from_the_newest_day_and_respects_since() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "events-20260114.jsonl", &[event(1), event(2), event(3)]);
        write(d.path(), "events-20260115.jsonl", &[event(4), event(5)]);
        let c = Capped::open(d.path(), Stream::Events, Some(3), None);
        assert_eq!((c.dropped(), seqs(c)), (2, vec![3, 4, 5]));
        let c = Capped::open(d.path(), Stream::Events, Some(1), NaiveDate::from_ymd_opt(2026, 1, 15));
        assert_eq!((c.dropped(), seqs(c)), (1, vec![5]), "only the days from `since` count");
        let c = Capped::open(d.path(), Stream::Events, None, None);
        assert_eq!((c.dropped(), seqs(c).len()), (0, 5));
    }
}
