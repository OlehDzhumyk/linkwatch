//! A line limit for readers of a stream: [`Capped`] reads a stream with more lines than the
//! limit from its newest lines, not its oldest. It serves [`super::load`] (`LoadOpts::max_lines`)
//! and the web endpoints that read session files (`/api/minutes`, `/api/sessions/{id}/events`).
//!
//! A long session shows what happens now. The oldest lines go first: a report that was cut at the
//! limit from the old end stopped at an old time and showed an old state as the current one.
//! The cut is made in whole day files, and inside the first day file that is read, by leaving out
//! its oldest lines.
//!
//! The count is an estimate that is close to what the reader returns. A line counts when its
//! light view ([`LineHead`]: `v` and `seq`) parses and its version is readable
//! (`stored_line::readable`, the rule of the reader). A malformed line, a blank line, a line of a
//! newer format version and a line of a `.jsonl` whose `seq` is already in the `.gz` of that day
//! do not count; the lines of a newer version in the days that the cut leaves out as a whole are
//! counted apart, so [`Capped::newer`] names them too. The count does not parse the whole record, so a line of this version that the
//! reader still rejects (an unknown `type`, a field of the wrong type) counts, and a `.gz` line
//! like that can raise the `seq` that the dedupe uses. Such lines are rare. The cut can then be a
//! few lines off: it can leave out a few more or fewer old lines than needed, and the stream can
//! hold a few lines more or fewer than `max`.

use crate::model::{Envelope, LineHead, Stream, stored_line};
use crate::store::{self, read};
use chrono::NaiveDate;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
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
    /// Lines of a newer format in the days before `first_day`: the reader does not open those
    /// files, so it cannot count them.
    newer_before: u64,
}

/// What the counting pass finds in one day file.
struct DayCount {
    day: NaiveDate,
    /// Lines that the reader returns.
    lines: usize,
    /// Lines of a newer format.
    newer: u64,
}

/// The envelopes of one stream, without the oldest ones when there are more than `max`.
pub struct Capped {
    it: read::EnvelopeIter,
    /// The first day file that is read, when the stream is cut.
    first_day: Option<NaiveDate>,
    left_out: usize,
    dropped: usize,
    /// Lines of a newer format in the days that are left out as a whole.
    newer_before: u64,
}

impl Capped {
    /// Reads `stream` in `dir`, from day `since` on when it is given, at most `max` lines
    /// (`None`: all of them). The newest lines are kept.
    pub fn open(dir: &Path, stream: Stream, max: Option<usize>, since: Option<NaiveDate>) -> Self {
        let cut = max.and_then(|m| plan(dir, stream, m, since));
        let it = match cut.as_ref().map(|c| c.first_day).or(since) {
            Some(day) => read::iter_since(dir, stream, day),
            None => read::iter(dir, stream),
        };
        let first_day = cut.as_ref().map(|c| c.first_day);
        let (left_out, dropped, newer_before) = cut.map_or((0, 0, 0), |c| (c.skip, c.dropped, c.newer_before));
        Self { it, first_day, left_out, dropped, newer_before }
    }

    /// Lines left out at the old end (0 when the stream fits in the limit).
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    /// The first day file that is read when the stream is cut: every line of an earlier day is
    /// left out. `None` when nothing is left out.
    pub(super) fn first_day(&self) -> Option<NaiveDate> {
        self.first_day
    }

    /// The lines of [`Capped::first_day`] that are left out. The reader then gives the kept
    /// lines only.
    pub(super) fn take_left_out(&mut self) -> impl Iterator<Item = Envelope> {
        std::iter::from_fn(|| {
            self.left_out = self.left_out.checked_sub(1)?;
            self.it.next()
        })
    }

    /// Malformed lines and unreadable files skipped so far.
    pub fn skipped(&self) -> u64 {
        self.it.skipped()
    }

    /// Lines of a newer format version skipped so far, with those of the days left out.
    pub fn newer(&self) -> u64 {
        self.newer_before + self.it.newer()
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
    let days = count_days(dir, stream, since);
    let total: usize = days.iter().map(|d| d.lines).sum();
    let dropped = total.checked_sub(max).filter(|d| *d > 0)?;
    let (mut before, mut newer_before) = (0, 0);
    for d in days {
        if dropped < before + d.lines {
            return Some(Cut { first_day: d.day, skip: dropped - before, dropped, newer_before });
        }
        before += d.lines;
        newer_before += d.newer;
    }
    None
}

impl Numbered for LineHead {
    fn v(&self) -> u32 {
        self.v
    }

    fn seq(&self) -> u64 {
        self.seq
    }
}

/// A light view of a line: what [`for_each_line`] needs of it to skip newer lines and drop copies.
pub(super) trait Numbered: DeserializeOwned {
    /// The format version of the line.
    fn v(&self) -> u32;
    fn seq(&self) -> u64;
}

/// The number of lines per day that the reader would return, oldest day first. The pass reads
/// each line as its [`LineHead`] and skips the rest of it: a whole [`Envelope`] (a tagged record
/// with many fields) is parsed once, by the reader that follows, not twice. A line counts when it
/// is a JSON object with a `v` and a `seq`, its version is readable, and it is not a copy of a
/// line of the `.gz` of its day ([`read::GzDedupe`]). The count can differ from the reader's by
/// the lines of this version that have a head but fail the full parse.
fn count_days(dir: &Path, stream: Stream, since: Option<NaiveDate>) -> Vec<DayCount> {
    let (mut lines, mut newer) = (BTreeMap::<NaiveDate, usize>::new(), BTreeMap::<NaiveDate, u64>::new());
    for_each_line(
        dir,
        stream,
        |day| since.is_none_or(|d| day >= d),
        |day, _: LineHead, _| *lines.entry(day).or_default() += 1,
        |day| *newer.entry(day).or_default() += 1,
    );
    let days: BTreeSet<NaiveDate> = lines.keys().chain(newer.keys()).copied().collect();
    days.into_iter()
        .map(|day| DayCount { day, lines: lines.get(&day).copied().unwrap_or(0), newer: newer.get(&day).copied().unwrap_or(0) })
        .collect()
}

/// Hands each line that counts (see [`count_days`]) of the days that `wanted` takes to `f`: its
/// day, its view `T` and its bytes. Oldest first. The day of each line of a newer format goes to
/// `newer`.
pub(super) fn for_each_line<T: Numbered>(
    dir: &Path,
    stream: Stream,
    wanted: impl Fn(NaiveDate) -> bool,
    mut f: impl FnMut(NaiveDate, T, &[u8]),
    mut newer: impl FnMut(NaiveDate),
) {
    let Ok(files) = store::list_stream_files(dir) else { return };
    let mut dedupe = read::GzDedupe::default();
    for file in files.into_iter().filter(|x| x.stream == stream && wanted(x.day)) {
        let Ok(mut lines) = read::open_lines(&file.path, file.gz) else { continue };
        // A read error (a truncated `.gz`) ends the file, as it does for the reader.
        while let Ok(Some(line)) = lines.next_line() {
            let read::Line::Ok(bytes) = line else { continue };
            let Ok(view) = serde_json::from_slice::<T>(bytes) else { continue };
            // A newer line is skipped before the dedupe, as the reader does.
            if !stored_line::readable(view.v()) {
                newer(file.day);
            } else if dedupe.keep(file.day, file.gz, view.seq()) {
                f(file.day, view, bytes);
            }
        }
    }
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
    fn the_counting_pass_counts_what_the_reader_returns_without_reading_the_records() {
        use std::io::Write;
        let d = tempfile::tempdir().unwrap();
        // A `seq` inside the text of a record is not the seq of its line.
        let tricky = r#"{"v":1,"run":"r","seq":7,"ts":"2026-01-15T10:00:07.000Z","mono_ns":0,"type":"event","kind":"note","text":"a \"seq\":99, {\"seq\":98}"}"#;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(([event(1), event(2)].join("\n") + "\n").as_bytes()).unwrap();
        std::fs::write(d.path().join("events-20260114.jsonl.gz"), gz.finish().unwrap()).unwrap();
        write(d.path(), "events-20260114.jsonl", &[event(2), event(3)]);
        write(
            d.path(),
            "events-20260115.jsonl",
            &[event(4), "[1,2]".into(), r#"{"seq":"x"}"#.into(), "   ".into(), tricky.into(), event(8), "{\"seq\":9".into()],
        );
        let counted = count_days(d.path(), Stream::Events, None);
        assert_eq!(
            counted.iter().map(|c| c.lines).collect::<Vec<_>>(),
            [3, 3],
            "day 1: seq 1, 2, 3; day 2: seq 4, 7, 8 and none of the bad lines"
        );
        let total: usize = counted.iter().map(|c| c.lines).sum();
        assert_eq!(total, read::iter(d.path(), Stream::Events).count(), "the same lines as the reader");
    }

    #[test]
    fn lines_of_a_newer_version_do_not_count_as_lines_kept() {
        // Task 0328: a downgrade. Day 1 has 150 lines of this version; day 2 has 100 lines of a
        // newer version that renamed the fields of this one. The newer lines are not read, so
        // they must not push the readable lines out of the limit.
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "events-20260114.jsonl", &(1..=150).map(event).collect::<Vec<_>>());
        let newer = |seq: u64| format!(r#"{{"v":{},"seq":{seq},"time":"2026-01-15T10:00:00.000Z"}}"#, crate::model::SCHEMA_VERSION + 1);
        write(d.path(), "events-20260115.jsonl", &(151..=250).map(newer).collect::<Vec<_>>());
        let mut c = Capped::open(d.path(), Stream::Events, Some(100), None);
        assert_eq!(c.dropped(), 50, "only the readable lines count");
        let kept: Vec<u64> = c.by_ref().map(|e| e.seq).collect();
        assert_eq!(kept, (51..=150).collect::<Vec<_>>(), "the newest 100 readable lines are kept");
        assert_eq!((c.newer(), c.skipped()), (100, 0), "the newer lines are named as newer, not as malformed");

        // Newer lines in a day that the cut leaves out as a whole are still named.
        write(d.path(), "events-20260113.jsonl", &(300..305).map(newer).collect::<Vec<_>>());
        write(d.path(), "events-20260116.jsonl", &(251..=350).map(event).collect::<Vec<_>>());
        let mut c = Capped::open(d.path(), Stream::Events, Some(100), None);
        assert_eq!((c.dropped(), c.by_ref().count()), (150, 100), "the days up to the newer day are left out; the newest day is kept");
        assert_eq!(c.newer(), 105, "5 + 100 newer lines, both in days that the cut leaves out as a whole");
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
