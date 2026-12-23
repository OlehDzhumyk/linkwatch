//! Readers for session directories: envelopes of one stream across days
//! (`.jsonl` and `.jsonl.gz`), the list of sessions, and summaries.
//!
//! All readers are synchronous and bounded per line; call them from a blocking thread.

use super::{META_FILE, SUMMARY_FILE, StreamFile, list_stream_files};
use crate::model::{Envelope, SessionMeta, Stream, Unread};
use chrono::NaiveDate;
use flate2::read::MultiGzDecoder;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

/// Longest line accepted. Longer lines are skipped as malformed.
pub const MAX_LINE: usize = 4 * 1024 * 1024;
/// Largest meta.json / summary.json accepted.
const MAX_SMALL_FILE: u64 = 4 * 1024 * 1024;

/// Reads lines with a length cap. Over-long lines are consumed and reported as `Line::TooLong`.
pub struct LineReader<R> {
    inner: R,
    buf: Vec<u8>,
    /// Bytes taken from `inner` so far, line ends and discarded rest of long lines included.
    bytes: u64,
}

pub enum Line<'a> {
    /// A complete or final line, without the trailing newline.
    Ok(&'a [u8]),
    TooLong,
}

impl<R: BufRead> LineReader<R> {
    pub fn new(inner: R) -> Self {
        Self { inner, buf: Vec::new(), bytes: 0 }
    }

    /// Next line, `None` at end of input or on a read error (logged by the caller's count).
    pub fn next_line(&mut self) -> io::Result<Option<Line<'_>>> {
        Ok(self.next_line_pos()?.map(|(line, _, _)| line))
    }

    /// Like [`next_line`](Self::next_line), plus whether the line ended with a newline (the
    /// last line of a file that is still written may not) and the number of bytes taken from the
    /// input up to and including this line.
    pub fn next_line_pos(&mut self) -> io::Result<Option<(Line<'_>, bool, u64)>> {
        self.buf.clear();
        let n = (&mut self.inner).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut self.buf)?;
        if n == 0 {
            return Ok(None);
        }
        self.bytes += n as u64;
        if self.buf.last() == Some(&b'\n') {
            self.buf.pop();
            return Ok(Some((Line::Ok(&self.buf), true, self.bytes)));
        }
        if self.buf.len() > MAX_LINE {
            // Discard the rest of this line.
            let mut terminated = false;
            loop {
                let chunk = self.inner.fill_buf()?;
                if chunk.is_empty() {
                    break;
                }
                if let Some(i) = chunk.iter().position(|&b| b == b'\n') {
                    self.inner.consume(i + 1);
                    self.bytes += i as u64 + 1;
                    terminated = true;
                    break;
                }
                let len = chunk.len();
                self.inner.consume(len);
                self.bytes += len as u64;
            }
            return Ok(Some((Line::TooLong, terminated, self.bytes)));
        }
        Ok(Some((Line::Ok(&self.buf), false, self.bytes)))
    }
}

type FileLines = LineReader<Box<dyn BufRead + Send>>;

/// Opens a stream file for reading, decompressing `.gz` files.
pub fn open_lines(path: &Path, gz: bool) -> io::Result<FileLines> {
    let f = File::open(path)?;
    let r: Box<dyn BufRead + Send> = if gz {
        Box::new(BufReader::with_capacity(64 * 1024, MultiGzDecoder::new(BufReader::new(f))))
    } else {
        Box::new(BufReader::with_capacity(64 * 1024, f))
    };
    Ok(LineReader::new(r))
}

/// What [`read_range`] did.
pub struct Chunk {
    /// Byte offset (in the uncompressed data) after the last line handed to the callback.
    pub end: u64,
    /// The data ended with a read error (for example a truncated gzip member).
    pub failed: bool,
}

/// Hands the lines of one stream file to `f`, from byte `from` of the (uncompressed) data on.
///
/// Used by the incremental reader: the caller keeps `end` and passes it as `from` next time.
/// With `hold_partial`, a last line without a newline is left alone and not counted: the writer
/// may be in the middle of it. `f` returns `false` to stop after the line it was given.
/// A `.gz` file is decompressed from its start to reach `from`.
pub fn read_range(path: &Path, gz: bool, from: u64, hold_partial: bool, f: impl FnMut(Line<'_>) -> bool) -> io::Result<Chunk> {
    let mut file = File::open(path)?;
    if gz {
        let mut dec = BufReader::with_capacity(64 * 1024, MultiGzDecoder::new(BufReader::new(file)));
        match io::copy(&mut (&mut dec).take(from), &mut io::sink()) {
            Ok(n) if n == from => Ok(run_lines(dec, from, hold_partial, f)),
            Ok(n) => Ok(Chunk { end: n, failed: false }),
            Err(_) => Ok(Chunk { end: from, failed: true }),
        }
    } else {
        io::Seek::seek(&mut file, io::SeekFrom::Start(from))?;
        Ok(run_lines(BufReader::with_capacity(64 * 1024, file), from, hold_partial, f))
    }
}

fn run_lines<R: BufRead>(reader: R, base: u64, hold_partial: bool, mut f: impl FnMut(Line<'_>) -> bool) -> Chunk {
    let mut lines = LineReader::new(reader);
    let mut out = Chunk { end: base, failed: false };
    loop {
        match lines.next_line_pos() {
            Ok(None) => break,
            Err(_) => {
                out.failed = true;
                break;
            }
            Ok(Some((line, terminated, bytes))) => {
                if hold_partial && !terminated {
                    break;
                }
                out.end = base + bytes;
                if !f(line) {
                    break;
                }
            }
        }
    }
    out
}

/// Iterator over the envelopes of one stream, oldest day first.
///
/// Malformed lines and unreadable files are skipped and counted in [`EnvelopeIter::skipped`],
/// lines of a newer format version in [`EnvelopeIter::newer`].
/// When a day exists both as `.gz` and as `.jsonl` (crash during compression), lines of the
/// `.jsonl` whose `seq` is already in the `.gz` are not returned twice.
pub struct EnvelopeIter {
    files: VecDeque<StreamFile>,
    /// Open file: reader, its day, whether it is gzip.
    cur: Option<(FileLines, NaiveDate, bool)>,
    dedupe: GzDedupe,
    skipped: u64,
    newer: u64,
}

impl EnvelopeIter {
    /// Number of malformed lines and unreadable files skipped so far.
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    /// Number of lines of a newer format version skipped so far ([`Unread::Newer`]).
    pub fn newer(&self) -> u64 {
        self.newer
    }

    fn open_next(&mut self) -> bool {
        while let Some(f) = self.files.pop_front() {
            match open_lines(&f.path, f.gz) {
                Ok(r) => {
                    self.cur = Some((r, f.day, f.gz));
                    return true;
                }
                Err(e) => {
                    tracing::debug!(path = %f.path.display(), error = %e, "store: cannot open file");
                    self.skipped += 1;
                }
            }
        }
        false
    }
}

/// The rule for a day that exists as `.gz` and as `.jsonl` (crash during compression): a line of
/// the `.jsonl` whose `seq` is already in the `.gz` is a copy. Files come oldest first and the
/// `.gz` of a day before its `.jsonl`. The one place of this rule: [`EnvelopeIter`] and the line
/// count of `session::Capped` both use it.
#[derive(Default)]
pub struct GzDedupe {
    /// Highest seq read from a `.gz` file of this day.
    gz_max: Option<(NaiveDate, u64)>,
}

impl GzDedupe {
    /// Whether the line with `seq` in the file of `day` is returned (`gz`: the file is a `.gz`).
    pub fn keep(&mut self, day: NaiveDate, gz: bool, seq: u64) -> bool {
        if gz {
            let max = match self.gz_max {
                Some((d, m)) if d == day => m.max(seq),
                _ => seq,
            };
            self.gz_max = Some((day, max));
            return true;
        }
        !matches!(self.gz_max, Some((d, m)) if d == day && seq <= m)
    }
}

enum Step {
    Eof,
    Broken,
    Bad,
    Newer,
    Blank,
    Env(Box<Envelope>),
}

impl Iterator for EnvelopeIter {
    type Item = Envelope;

    fn next(&mut self) -> Option<Envelope> {
        loop {
            if self.cur.is_none() && !self.open_next() {
                return None;
            }
            let (reader, day, gz) = self.cur.as_mut()?;
            let (day, gz) = (*day, *gz);
            let step = match reader.next_line() {
                Ok(None) => Step::Eof,
                // Truncated gzip or IO error: give up on this file.
                Err(_) => Step::Broken,
                Ok(Some(Line::TooLong)) => Step::Bad,
                Ok(Some(Line::Ok(bytes))) if bytes.iter().all(u8::is_ascii_whitespace) => Step::Blank,
                Ok(Some(Line::Ok(bytes))) => match Envelope::from_line(bytes) {
                    Ok(env) => Step::Env(Box::new(env)),
                    Err(Unread::Malformed) => Step::Bad,
                    Err(Unread::Newer) => Step::Newer,
                },
            };
            let env = match step {
                Step::Eof => {
                    self.cur = None;
                    continue;
                }
                Step::Broken => {
                    self.skipped += 1;
                    self.cur = None;
                    continue;
                }
                Step::Bad => {
                    self.skipped += 1;
                    continue;
                }
                Step::Newer => {
                    self.newer += 1;
                    continue;
                }
                Step::Blank => continue,
                Step::Env(env) => *env,
            };
            if !self.dedupe.keep(day, gz, env.seq) {
                continue;
            }
            return Some(env);
        }
    }
}

/// Iterates envelopes of `stream` in `session_dir` across days (`.jsonl` and `.jsonl.gz`),
/// skipping malformed lines (see [`EnvelopeIter::skipped`]).
pub fn iter(session_dir: &Path, stream: Stream) -> EnvelopeIter {
    let files = match list_stream_files(session_dir) {
        Ok(v) => v.into_iter().filter(|f| f.stream == stream).collect(),
        Err(_) => VecDeque::new(),
    };
    EnvelopeIter { files, cur: None, dedupe: GzDedupe::default(), skipped: 0, newer: 0 }
}

/// Like [`iter`], but skips day files before `since`.
pub fn iter_since(session_dir: &Path, stream: Stream, since: NaiveDate) -> EnvelopeIter {
    let mut it = iter(session_dir, stream);
    it.files.retain(|f| f.day >= since);
    it
}

/// All session directories of `data_dir` with a readable meta.json, oldest first.
pub fn sessions(data_dir: &Path) -> Vec<(PathBuf, SessionMeta)> {
    let Ok(rd) = std::fs::read_dir(data_dir) else {
        return Vec::new();
    };
    let mut out: Vec<(PathBuf, SessionMeta)> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let dir = e.path();
            let meta = read_json_file::<SessionMeta>(&dir.join(META_FILE))?;
            Some((dir, meta))
        })
        .collect();
    out.sort_by(|a, b| a.1.started.cmp(&b.1.started).then_with(|| a.0.cmp(&b.0)));
    out
}

/// summary.json of a session, if it exists and is valid JSON. Its verdicts have their full names
/// (`verdict_stored`).
pub fn summary(session_dir: &Path) -> Option<serde_json::Value> {
    let mut v = read_json_file(&session_dir.join(SUMMARY_FILE))?;
    crate::model::verdict_stored::in_full(&mut v);
    Some(v)
}

/// Time of the last heartbeat written in a session (its `heartbeat` file).
pub fn last_heartbeat(session_dir: &Path) -> Option<chrono::DateTime<chrono::Utc>> {
    #[derive(serde::Deserialize)]
    struct Ts {
        ts: chrono::DateTime<chrono::Utc>,
    }
    read_json_file::<Ts>(&session_dir.join(super::HEARTBEAT_FILE)).map(|t| t.ts)
}

/// Reads a small JSON file (size-capped). `None` on any error.
pub fn read_json_file<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let f = File::open(path).ok()?;
    let mut buf = Vec::new();
    f.take(MAX_SMALL_FILE + 1).read_to_end(&mut buf).ok()?;
    if buf.len() as u64 > MAX_SMALL_FILE {
        return None;
    }
    serde_json::from_slice(&buf).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn line_reader_caps_long_lines() {
        let mut data = vec![b'x'; MAX_LINE + 10];
        data.extend_from_slice(b"\nok\nlast");
        let mut r = LineReader::new(Cursor::new(data));
        assert!(matches!(r.next_line().unwrap(), Some(Line::TooLong)));
        assert!(matches!(r.next_line().unwrap(), Some(Line::Ok(b"ok"))));
        assert!(matches!(r.next_line().unwrap(), Some(Line::Ok(b"last"))));
        assert!(r.next_line().unwrap().is_none());
    }

    fn collect(path: &Path, gz: bool, from: u64, hold: bool) -> (Vec<String>, Chunk) {
        let mut got = Vec::new();
        let c = read_range(path, gz, from, hold, |l| {
            if let Line::Ok(b) = l {
                got.push(String::from_utf8_lossy(b).into_owned());
            }
            true
        })
        .unwrap();
        (got, c)
    }

    #[test]
    fn read_range_resumes_and_holds_a_partial_last_line() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("events-20260101.jsonl");
        std::fs::write(&p, b"one\ntwo\nthr").unwrap();
        let (got, c) = collect(&p, false, 0, true);
        assert_eq!((got, c.end), (vec!["one".into(), "two".into()], 8), "the partial line stays");
        std::fs::write(&p, b"one\ntwo\nthree\nfour\n").unwrap();
        let (got, c) = collect(&p, false, 8, true);
        assert_eq!((got, c.end), (vec!["three".into(), "four".into()], 19));
        // A file that is no longer written: the last line without newline counts.
        std::fs::write(&p, b"one\ntwo").unwrap();
        let (got, c) = collect(&p, false, 4, false);
        assert_eq!((got, c.end), (vec!["two".into()], 7));
    }

    #[test]
    fn read_range_skips_bytes_of_a_gzip_file_like_a_plain_one() {
        use flate2::{Compression, write::GzEncoder};
        use std::io::Write;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("events-20260101.jsonl.gz");
        let mut enc = GzEncoder::new(File::create(&p).unwrap(), Compression::fast());
        enc.write_all(b"one\ntwo\nthree\n").unwrap();
        enc.finish().unwrap();
        let (got, c) = collect(&p, true, 4, true);
        assert_eq!((got, c.end, c.failed), (vec!["two".into(), "three".into()], 14, false));
        let (got, c) = collect(&p, true, 14, true);
        assert_eq!((got.len(), c.end), (0, 14));
        let (_, c) = collect(&p, true, 99, true);
        assert_eq!(c.end, 14, "a short file is not read past its end");
    }

    #[test]
    fn missing_dir_is_empty() {
        let mut it = iter(Path::new("/no/such/dir"), Stream::Events);
        assert!(it.next().is_none());
        assert!(sessions(Path::new("/no/such/dir")).is_empty());
    }
}
