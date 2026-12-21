//! A session that is read incrementally: [`LiveSession::refresh`] takes only the lines that the
//! writer added since the last call, and [`LiveSession::report`] gives the result of
//! [`super::load`] for everything read so far (docs/ARCHITECTURE.md R9).
//!
//! # Read positions
//!
//! A stream is a list of day files (`samples-YYYYMMDD.jsonl`, later `.jsonl.gz`). The position of
//! a stream is one [`Cursor`]: the day being read, and how many bytes of that day were taken.
//! Bytes are counted in the uncompressed data, so the position survives the writer's day
//! rotation: when the day file is gzipped, its `.gz` holds the same bytes (plus, after a restart
//! on the same day, the earlier part), and the reader skips what it already has.
//!
//! - The newest day file may still grow: a last line without a newline is left for the next
//!   refresh. Older days are final and are read to the end.
//! - A `.gz` file is read again only when its size changed (it appeared, or the writer appended
//!   a member to it).
//! - When both `.gz` and `.jsonl` of a day exist (the writer died during gzip), lines of the
//!   `.jsonl` with a `seq` that the `.gz` already has are skipped, as `store::read::iter` does.
//! - A file that shrank is not what this reader saw before. The session is then read again
//!   from the start.
//! - A day that the reader has left is final, unless something writes to it again. A host with no
//!   real-time clock can do that: after a restart its clock is still on the day before, and the
//!   writer appends to the files of that day. The reader remembers the sizes of the files of
//!   every day it left. If one changed (a new line, or a new `.jsonl` next to the `.gz`), the
//!   lines are not in the order in which a full load reads them, so the session is read again
//!   from the start. Gzip of a left day (the `.jsonl` becomes a `.gz`) is not a change.

use super::acc::Acc;
use super::seed::is_hop_note;
use super::{LoadOpts, SessionResult};
use crate::analyze::hop::event_first;
use crate::model::{Envelope, EventKind, Record, Stream, Unread};
use crate::store::{self, StreamFile, read};
use chrono::NaiveDate;
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// A running session, read a little at a time.
pub struct LiveSession {
    dir: PathBuf,
    opts: LoadOpts,
    /// The first day read: the analysis window (ADR 0013 D5). `None` reads every day.
    from_day: Option<NaiveDate>,
    acc: Acc,
    /// One per stream, in the order of [`READ_ORDER`].
    cursors: [Cursor; READ_ORDER.len()],
    /// The most events that a refresh held at once ([`Merge`]). A test counter, because no report
    /// shows it: a reader that holds every event gives the order of `by_time`, so the same result,
    /// and only its memory grows with the session.
    #[cfg(test)]
    pub(super) held_peak: usize,
}

/// The order in which [`LiveSession::refresh`] reads the streams. The new hop notes and `start`
/// events are held and go in between the new samples by the ordering rule
/// (`analyze::hop::event_first`), as in [`super::load`] (`by_time`); see [`Merge`].
const READ_ORDER: [Stream; 5] = [Stream::Events, Stream::Samples, Stream::Wifi, Stream::Speed, Stream::Host];

/// How far one stream has been read.
#[derive(Default)]
struct Cursor {
    /// The day being read; `None` before the first file.
    day: Option<NaiveDate>,
    /// Size of the day's `.gz` when it was last read (0: none yet).
    gz_size: u64,
    /// Bytes of the day's `.gz` taken, uncompressed.
    gz_bytes: u64,
    /// Bytes of the day's `.jsonl` taken.
    plain_bytes: u64,
    /// Highest `seq` taken from this day.
    max_seq: Option<u64>,
    /// The days that were read to their end and left, with the sizes of their files then.
    earlier: Vec<(NaiveDate, DaySizes)>,
}

/// The sizes of the files of one day. `None`: no such file, or an empty one.
#[derive(Clone, Copy, PartialEq, Default)]
struct DaySizes {
    gz: Option<u64>,
    plain: Option<u64>,
}

/// What happened to the files of a day that was left.
#[derive(PartialEq)]
enum Change {
    None,
    /// The `.jsonl` was gzipped: the same lines in another file.
    Gzipped,
    /// Lines were added to the day.
    Written,
}

impl DaySizes {
    /// The sizes of the files of `day` among `files` now.
    fn of(files: &[StreamFile], day: NaiveDate) -> Self {
        let size = |gz: bool| {
            let f = files.iter().find(|f| f.day == day && f.gz == gz)?;
            std::fs::metadata(&f.path).ok().map(|m| m.len()).filter(|n| *n > 0)
        };
        Self { gz: size(true), plain: size(false) }
    }

    /// How `self` (now) differs from `was`.
    fn since(self, was: Self) -> Change {
        if self == was || self == Self::default() {
            // Same, or removed (retention): what the reader has stays valid.
            Change::None
        } else if was.plain.is_some() && self.gz >= was.gz && (self.plain.is_none() || self.plain == was.plain) {
            // Half done (the `.gz` is in place, the `.jsonl` is not yet removed) or done.
            Change::Gzipped
        } else {
            Change::Written
        }
    }
}

enum Step {
    Done,
    /// A file moved while it was read (gzip finished): list the files again.
    Retry,
    /// A file is shorter than what was read from it: start over.
    Shrunk,
}

/// Tries per stream and refresh when files move under the reader.
const RETRIES: usize = 3;

impl LiveSession {
    /// Opens the session folder. Reads no lines; [`refresh`](Self::refresh) does.
    ///
    /// `meta.json` is read here, once. Without it the analyzer cannot know the tick length, so
    /// the web opens only sessions that have it.
    pub fn open(dir: &Path, opts: LoadOpts) -> anyhow::Result<Self> {
        Self::open_from(dir, opts, None)
    }

    /// [`LiveSession::open`] for the analysis window of continuous mode: the day files before
    /// `from_day` are not read, and the report names the start of the kept data (ADR 0013 D4).
    pub fn open_from(dir: &Path, mut opts: LoadOpts, from_day: Option<NaiveDate>) -> anyhow::Result<Self> {
        // The line limit protects a request that reads a whole session. This reader takes only
        // new lines, and a limit would freeze the report for good once it was reached.
        opts.max_lines = None;
        Ok(Self {
            dir: dir.to_path_buf(),
            acc: Acc::from_day(dir, &opts, from_day)?,
            opts,
            from_day,
            cursors: Default::default(),
            #[cfg(test)]
            held_peak: 0,
        })
    }

    /// Reads the lines that were added since the last call. Returns how many it took.
    /// Cost: the size of the new data, plus one pass over a gzip file when the writer just
    /// compressed the day that is being read.
    pub fn refresh(&mut self) -> usize {
        if let Some(n) = self.read_new() {
            return n;
        }
        tracing::warn!("session {}: a file got shorter; reading the session again", store::session_id::stamp_of(&self.acc.id));
        match Acc::from_day(&self.dir, &self.opts, self.from_day) {
            Ok(acc) => {
                self.acc = acc;
                self.cursors = Default::default();
                self.read_new().unwrap_or(0)
            }
            Err(_) => 0,
        }
    }

    /// `None` when a file shrank.
    fn read_new(&mut self) -> Option<usize> {
        let before = self.acc.count;
        let mut merge = Merge {
            acc: &mut self.acc,
            notes: VecDeque::new(),
            hold: false,
            #[cfg(test)]
            peak: 0,
        };
        for (st, cur) in READ_ORDER.into_iter().zip(self.cursors.iter_mut()) {
            merge.hold = st == Stream::Events;
            if st != Stream::Events && st != Stream::Samples {
                merge.flush();
            }
            for _ in 0..RETRIES {
                match cur.advance(&self.dir, st, self.from_day, &mut merge) {
                    Step::Done => break,
                    Step::Retry => continue,
                    Step::Shrunk => return None,
                }
            }
        }
        merge.flush();
        #[cfg(test)]
        {
            self.held_peak = self.held_peak.max(merge.peak);
        }
        Some(self.acc.count - before)
    }

    /// What [`super::load`] gives for the lines read so far.
    ///
    /// Cost: the analyzer's finishing stages, which depend on the session length (they work on
    /// the data the analyzer keeps), not on the number of lines on disk.
    pub fn report(&mut self) -> SessionResult {
        self.acc.result(&self.opts)
    }

    /// The first day that this reader reads (`None`: every day).
    pub fn from_day(&self) -> Option<NaiveDate> {
        self.from_day
    }
}

/// Where the lines of one refresh go. The new hop notes ([`is_hop_note`]) and `start` events are
/// held ([`held`]), and each goes in before the first new sample that [`event_first`] puts after
/// it: the order of `by_time`, so the ISP hop rule (`analyze::hop`) and the gap of a restart
/// (`restart_gap`) see what a full load gives them. All other lines are pushed at once, so the
/// first refresh of a long session holds neither its samples nor its heartbeats.
///
/// Limit: after a clock step back between two runs, `by_time` can keep a note behind an event of
/// the older run that has a later time. Here the note goes in by its own time.
///
/// Limit: an event that the writer puts on disk after this refresh read the events, but before a
/// later sample that it reads, comes in the next refresh, after that sample.
struct Merge<'a> {
    acc: &'a mut Acc,
    notes: VecDeque<Envelope>,
    /// Hold the events of [`held`] that come (the event stream is being read).
    hold: bool,
    /// The longest `notes` was.
    #[cfg(test)]
    peak: usize,
}

/// The events that wait for the samples before them: hop notes, and `start` (one per run).
fn held(env: &Envelope) -> bool {
    is_hop_note(env) || matches!(env.rec, Record::Event(EventKind::Start { .. }))
}

impl Merge<'_> {
    fn take(&mut self, env: Envelope) {
        if self.hold && held(&env) {
            self.notes.push_back(env);
            #[cfg(test)]
            {
                self.peak = self.peak.max(self.notes.len());
            }
            return;
        }
        if matches!(env.rec, Record::Sample(_)) {
            let before = self.notes.iter().take_while(|e| event_first(e, &env)).count();
            for e in self.notes.drain(..before) {
                self.acc.push(e);
            }
        }
        self.acc.push(env);
    }

    /// The held notes that no new sample comes after.
    fn flush(&mut self) {
        for e in self.notes.drain(..) {
            self.acc.push(e);
        }
    }
}

impl Cursor {
    /// Reads what is new in the files of `stream`, from day `from_day` on (the analysis window).
    fn advance(&mut self, dir: &Path, stream: Stream, from_day: Option<NaiveDate>, m: &mut Merge<'_>) -> Step {
        let Ok(all) = store::list_stream_files(dir) else { return Step::Done };
        let files: Vec<StreamFile> = all.into_iter().filter(|f| f.stream == stream && from_day.is_none_or(|d| f.day >= d)).collect();
        let mut days: Vec<NaiveDate> = files.iter().map(|f| f.day).collect();
        days.dedup();
        let Some(&newest) = days.last() else { return Step::Done };
        if self.earlier_days_written(&files, &days) {
            return Step::Shrunk;
        }
        let from_day = self.day;
        for day in days.into_iter().filter(|d| from_day.is_none_or(|c| *d >= c)) {
            if self.day != Some(day) {
                self.leave_day(dir, stream, day);
            }
            let of_day = |gz: bool| files.iter().find(|f| f.day == day && f.gz == gz);
            let step = self.read_day(of_day(true), of_day(false), day == newest, m);
            if !matches!(step, Step::Done) {
                return step;
            }
        }
        Step::Done
    }

    /// Whether a day that was left has new lines, or a day older than the one being read appeared.
    /// Gzip of a left day is not new data; the sizes are then updated.
    fn earlier_days_written(&mut self, files: &[StreamFile], days: &[NaiveDate]) -> bool {
        for (day, was) in &mut self.earlier {
            let now = DaySizes::of(files, *day);
            match now.since(*was) {
                Change::None => {}
                Change::Gzipped => *was = now,
                Change::Written => return true,
            }
        }
        let unknown = |d: &NaiveDate| self.day.is_some_and(|c| *d < c) && !self.earlier.iter().any(|(e, _)| e == d);
        days.iter().any(unknown)
    }

    /// Moves to `day`: the day that was read until now is final, so its file sizes are noted.
    fn leave_day(&mut self, dir: &Path, stream: Stream, day: NaiveDate) {
        let mut earlier = std::mem::take(&mut self.earlier);
        if let Some(left) = self.day {
            // The files are listed again: the writer may have gzipped the day since the last listing.
            let files: Vec<StreamFile> =
                store::list_stream_files(dir).unwrap_or_default().into_iter().filter(|f| f.stream == stream).collect();
            earlier.push((left, DaySizes::of(&files, left)));
        }
        *self = Cursor { day: Some(day), earlier, ..Default::default() };
    }

    /// The `.gz` part of the day first, then the `.jsonl` part.
    fn read_day(&mut self, gz: Option<&StreamFile>, plain: Option<&StreamFile>, newest: bool, m: &mut Merge<'_>) -> Step {
        if let Some(f) = gz {
            let Ok(size) = std::fs::metadata(&f.path).map(|m| m.len()) else { return Step::Retry };
            if size < self.gz_size {
                return Step::Shrunk;
            }
            if size != self.gz_size {
                // New or grown: the writer appended what was in the `.jsonl` (all of it, so the
                // bytes taken from the `.jsonl` are now bytes of the `.gz`).
                let from = self.gz_bytes + self.plain_bytes;
                match self.take_lines(&f.path, true, from, false, m, false) {
                    Ok(end) => {
                        self.gz_bytes = end;
                        self.plain_bytes = 0;
                        self.gz_size = size;
                    }
                    Err(Step::Retry) => return Step::Retry,
                    Err(other) => return other,
                }
            }
        }
        if let Some(f) = plain {
            let Ok(len) = std::fs::metadata(&f.path).map(|m| m.len()) else { return Step::Retry };
            if len < self.plain_bytes {
                return Step::Shrunk;
            }
            match self.take_lines(&f.path, false, self.plain_bytes, newest, m, self.gz_size > 0) {
                Ok(end) => self.plain_bytes = end,
                Err(other) => return other,
            }
        }
        Step::Done
    }

    /// Takes the lines of one file from byte `from`. Returns the offset after the last line taken.
    /// `dedup`: skip lines whose `seq` the day already has (a `.jsonl` next to its `.gz`).
    fn take_lines(&mut self, path: &Path, gz: bool, from: u64, hold_partial: bool, m: &mut Merge<'_>, dedup: bool) -> Result<u64, Step> {
        let known = if dedup { self.max_seq } else { None };
        let (mut skipped, mut newer) = (0u64, 0u64);
        let mut max_seq = self.max_seq;
        let chunk = read::read_range(path, gz, from, hold_partial, |line| {
            let read::Line::Ok(bytes) = line else {
                skipped += 1;
                return true;
            };
            if bytes.iter().all(u8::is_ascii_whitespace) {
                return true;
            }
            let env = match Envelope::from_line(bytes) {
                Ok(env) => env,
                Err(Unread::Malformed) => {
                    skipped += 1;
                    return true;
                }
                Err(Unread::Newer) => {
                    newer += 1;
                    return true;
                }
            };
            if known.is_some_and(|m| env.seq <= m) {
                return true;
            }
            max_seq = Some(max_seq.map_or(env.seq, |m| m.max(env.seq)));
            m.take(env);
            true
        });
        m.acc.skipped += skipped;
        m.acc.newer += newer;
        self.max_seq = max_seq;
        match chunk {
            Ok(c) => {
                if c.failed {
                    // A truncated or broken file: what follows the break is lost, as in a full load.
                    m.acc.skipped += 1;
                }
                Ok(c.end)
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Err(Step::Retry),
            Err(e) => {
                tracing::debug!(path = %path.display(), error = %e, "session: cannot open file");
                m.acc.skipped += 1;
                // Do not count the same file again at every refresh.
                Ok(from)
            }
        }
    }
}
