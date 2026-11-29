//! A line limit for readers of a stream: [`Capped`] reads a stream with more lines than the
//! limit from its newest lines, not its oldest. It serves [`super::load`] (`LoadOpts::max_lines`)
//! and the web endpoints that read session files (`/api/minutes`, `/api/sessions/{id}/events`).
//!
//! A long session shows what happens now. The oldest lines go first: a report that was cut at the
//! limit from the old end stopped at an old time and showed an old state as the current one.
//! The cut is made in whole day files, and inside the first day file that is read, by leaving out
//! its oldest lines.
//!
//! A line counts when the reader would return it: a malformed line, a blank line and a line of a
//! `.jsonl` whose `seq` is already in the `.gz` of that day do not count, so the number of lines
//! left out is the number of lines that the reader would have returned.

use crate::model::{Envelope, Stream};
use crate::store::{self, read};
use chrono::NaiveDate;
use std::path::Path;

/// The shortest line the reader returns (`{"v":1,"seq":1,"ts":"…","type":"…"}`) is longer than
/// this. It turns the size of the files into an upper bound for their number of lines.
const MIN_LINE_BYTES: u64 = 16;

/// Deflate cannot make data more than this many times larger: the bound for a `.gz` file.
const GZ_MAX_RATIO: u64 = 1032;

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

/// The cut for `stream`, or `None` when it has at most `max` lines.
fn plan(dir: &Path, stream: Stream, max: usize, since: Option<NaiveDate>) -> Option<Cut> {
    if !may_exceed(dir, stream, max, since) {
        return None;
    }
    let mut it = match since {
        Some(day) => read::iter_since(dir, stream, day),
        None => read::iter(dir, stream),
    };
    let mut days: Vec<(NaiveDate, usize)> = Vec::new();
    while it.next().is_some() {
        let day = it.day()?;
        match days.last_mut() {
            Some((d, n)) if *d == day => *n += 1,
            _ => days.push((day, 1)),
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

/// Whether the files of `stream` can hold more than `max` lines, judged by their size alone. When
/// they cannot, the counting pass (which reads and parses every line) is not needed.
fn may_exceed(dir: &Path, stream: Stream, max: usize, since: Option<NaiveDate>) -> bool {
    let Ok(files) = store::list_stream_files(dir) else { return false };
    let bound = files
        .into_iter()
        .filter(|f| f.stream == stream && since.is_none_or(|d| f.day >= d))
        .map(|f| {
            let len = std::fs::metadata(&f.path).map_or(0, |m| m.len());
            if f.gz { len.saturating_mul(GZ_MAX_RATIO) } else { len }
        })
        .fold(0u64, u64::saturating_add)
        / MIN_LINE_BYTES;
    bound > max as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, lines: &[String]) {
        std::fs::write(dir.join(name), lines.join("\n") + "\n").unwrap();
    }

    fn event(seq: u64) -> String {
        format!(
            r#"{{"v":1,"run":"r","seq":{seq},"ts":"2026-01-15T10:00:{:02}.000Z","mono_ns":0,"type":"event","kind":"note","text":"n{seq}"}}"#,
            seq % 60
        )
    }

    fn seqs(c: Capped) -> Vec<u64> {
        c.map(|e| e.seq).collect()
    }

    #[test]
    fn small_files_skip_the_counting_pass() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "events-20260115.jsonl", &[event(1), event(2)]);
        assert!(!may_exceed(d.path(), Stream::Events, 1_000, None), "a few hundred bytes cannot hold 1000 lines");
        assert!(may_exceed(d.path(), Stream::Events, 2, None), "the bound is an upper bound: it may say yes");
        assert!(!may_exceed(d.path(), Stream::Events, 2, NaiveDate::from_ymd_opt(2026, 1, 16)), "days before `since` are not counted");
    }

    #[test]
    fn bad_and_duplicate_lines_do_not_count_as_lines_left_out() {
        let d = tempfile::tempdir().unwrap();
        // Five valid lines with two bad lines and a blank line between them.
        write(
            d.path(),
            "events-20260115.jsonl",
            &[event(1), "{bad".into(), event(2), "".into(), event(3), "{bad".into(), event(4), event(5)],
        );
        let c = Capped::open(d.path(), Stream::Events, Some(3), None);
        assert_eq!(c.dropped(), 2, "two valid lines are left out, not four");
        assert_eq!(seqs(c), [3, 4, 5], "the newest three valid lines are kept");
    }

    #[test]
    fn a_line_in_the_gz_and_the_jsonl_of_one_day_counts_once() {
        use std::io::Write;
        let d = tempfile::tempdir().unwrap();
        // A crash during compression: lines 2 and 3 are in both files of the day.
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(([event(1), event(2), event(3)].join("\n") + "\n").as_bytes()).unwrap();
        std::fs::write(d.path().join("events-20260115.jsonl.gz"), gz.finish().unwrap()).unwrap();
        write(d.path(), "events-20260115.jsonl", &[event(2), event(3), event(4), event(5)]);
        let c = Capped::open(d.path(), Stream::Events, Some(3), None);
        assert_eq!(c.dropped(), 2, "five different lines, not seven");
        assert_eq!(seqs(c), [3, 4, 5]);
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
