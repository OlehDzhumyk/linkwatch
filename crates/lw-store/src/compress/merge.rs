//! The lines of one day in two files, a `.gz` and a plain one (task 0802): which lines are the
//! same, and one stream of all of them. The files are read line by line; only one 64-bit key for
//! each line of one file is in memory.

use crate::model::{Envelope, Unread};
use crate::read::{Line, LineReader, open_lines};
use std::collections::HashSet;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, BufRead, Write};
use std::path::Path;

struct DayLine {
    bytes: Vec<u8>,
    /// The same key: the same line. The run and the `seq` of a line that this version reads (a
    /// damaged copy can have another value in it), else all its bytes.
    key: u64,
    seq: Option<u64>,
    malformed: bool,
}

impl DayLine {
    fn new(bytes: &[u8]) -> Self {
        let mut h = DefaultHasher::new();
        let env = Envelope::from_line(bytes);
        match &env {
            Ok(env) => (true, &env.run, env.seq).hash(&mut h),
            Err(_) => (false, bytes).hash(&mut h),
        }
        let malformed = matches!(env, Err(Unread::Malformed));
        Self { bytes: bytes.to_vec(), key: h.finish(), seq: env.ok().map(|e| e.seq), malformed }
    }
}

/// The lines of one of the two files.
struct Source {
    lines: LineReader<Box<dyn BufRead + Send>>,
    gz: bool,
    /// Why the `.gz` ended before its end.
    damage: Option<io::Error>,
    /// Lines longer than `read::MAX_LINE`: no reader takes them, and [`merge`] drops them.
    too_long: u64,
}

impl Source {
    fn open(path: &Path, gz: bool) -> io::Result<Self> {
        Ok(Self { lines: open_lines(path, gz)?, gz, damage: None, too_long: 0 })
    }

    /// The next line. Damaged gzip data is the end of the file, as for each reader. An error of the
    /// OS is not: the same data may be readable at the next try.
    fn next(&mut self) -> io::Result<Option<DayLine>> {
        while self.damage.is_none() {
            match self.lines.next_line() {
                Ok(Some(Line::Ok(bytes))) => return Ok(Some(DayLine::new(bytes))),
                Ok(Some(Line::TooLong)) => self.too_long += 1,
                Ok(None) => return Ok(None),
                Err(e) if self.gz && e.raw_os_error().is_none() => self.damage = Some(e),
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }
}

/// The `.gz` of a day, read to its end.
pub(super) struct OldGz {
    keys: HashSet<u64>,
    pub damage: Option<io::Error>,
}

impl OldGz {
    /// `None`: there is no such file.
    pub(super) fn read(gz: &Path) -> io::Result<Option<Self>> {
        let mut source = match Source::open(gz, true) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let keys = keys(&mut source)?;
        Ok(Some(Self { keys, damage: source.damage }))
    }

    /// Whether `src` can go: it is empty, or this `.gz` is whole and has every line of it.
    pub(super) fn holds_all(&self, src: &Path) -> io::Result<bool> {
        if fs::metadata(src)?.len() == 0 {
            return Ok(true);
        }
        if self.damage.is_some() {
            return Ok(false);
        }
        let mut source = Source::open(src, false)?;
        while let Some(line) = source.next()? {
            if !self.keys.contains(&line.key) {
                return Ok(false);
            }
        }
        Ok(source.too_long == 0)
    }
}

fn keys(source: &mut Source) -> io::Result<HashSet<u64>> {
    let mut keys = HashSet::new();
    while let Some(line) = source.next()? {
        keys.insert(line.key);
    }
    Ok(keys)
}

/// The counts of [`merge`] for the journal.
#[derive(Debug, Default)]
pub(super) struct Merged {
    /// Lines that only the damaged `.gz` had.
    pub only_in_gz: u64,
    /// Lines of the damaged `.gz` that no reader takes: dropped.
    pub unreadable: u64,
    /// Lines longer than `read::MAX_LINE` of the plain file: dropped.
    pub too_long_plain: u64,
    /// The same for a whole `.gz`.
    pub too_long_gz: u64,
}

/// Writes each line of the two files to `out` one time, in the order of `seq`. Of a line in both
/// files the copy of a whole `.gz` stays (gzip has a checksum), but not that of a damaged one.
pub(super) fn merge(gz: &Path, src: &Path, old: OldGz, out: &mut impl Write) -> io::Result<Merged> {
    let damaged = old.damage.is_some();
    let (gz, plain) = (Source::open(gz, true)?, Source::open(src, false)?);
    let (mut first, mut second, mut known) =
        if damaged { (plain, gz, keys(&mut Source::open(src, false)?)?) } else { (gz, plain, old.keys) };
    let mut done = Merged::default();
    let mut next_new = |done: &mut Merged| -> io::Result<Option<DayLine>> {
        while let Some(line) = second.next()? {
            if damaged && line.malformed {
                done.unreadable += 1;
            } else if known.insert(line.key) {
                done.only_in_gz += u64::from(damaged);
                return Ok(Some(line));
            }
        }
        Ok(None)
    };
    let (mut a, mut b) = (first.next()?, next_new(&mut done)?);
    loop {
        let b_first = match (&a, &b) {
            (None, None) => break,
            (Some(_), None) => false,
            (None, Some(_)) => true,
            // A line without `seq` stays behind the line before it.
            (Some(a), Some(b)) => a.seq.is_some() && b.seq < a.seq,
        };
        let line = if b_first { std::mem::replace(&mut b, next_new(&mut done)?) } else { std::mem::replace(&mut a, first.next()?) };
        if let Some(line) = line {
            out.write_all(&line.bytes)?;
            out.write_all(b"\n")?;
        }
    }
    if damaged {
        done.too_long_plain = first.too_long;
        done.unreadable += second.too_long;
    } else {
        done.too_long_gz = first.too_long;
        done.too_long_plain = second.too_long;
    }
    Ok(done)
}
