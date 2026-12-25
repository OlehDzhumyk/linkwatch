//! Crash recovery of a session directory: repairs torn file tails, removes temporary
//! files and duplicate day files, finds the last valid `seq`, and reads heartbeat files.

use super::claim::claim;
use super::compress::{is_copy, source_of_tmp};
use super::limits::STEP_DAYS;
use super::read::{Line, open_lines};
use super::session_id::{journal_error, journal_path};
use super::{HEARTBEAT_FILE, StreamFile, list_stream_files};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Lines longer than this at the tail are treated as garbage.
const MAX_TAIL_LINE: u64 = super::read::MAX_LINE as u64;
/// At most this many invalid lines are removed from one tail.
const MAX_TAIL_REPAIRS: usize = 64;

/// Content of the `heartbeat` file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Heartbeat {
    pub ts: DateTime<Utc>,
    pub boot_id: String,
    pub mono_ns: u64,
    /// CLOCK_BOOTTIME in ns at `ts` (counts the sleep). Absent: a version before task 0827 wrote
    /// the file, or the clock was not readable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot_ns: Option<u64>,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct TailRepair {
    pub last_seq: Option<u64>,
    /// The clocks of the last valid line (`None` for a line without `ts`).
    pub last: Option<LineTime>,
    pub truncated_bytes: u64,
}

/// When a line was made. The order takes the later `ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LineTime {
    pub ts: DateTime<Utc>,
    /// CLOCK_MONOTONIC in ns (`Envelope::mono_ns`); 0: the line has none.
    pub mono_ns: u64,
}

/// What recovery reads of a line.
#[derive(Deserialize)]
struct Head {
    seq: u64,
    #[serde(default)]
    ts: Option<DateTime<Utc>>,
    #[serde(default)]
    mono_ns: u64,
}

impl Head {
    fn time(&self) -> Option<LineTime> {
        self.ts.map(|ts| LineTime { ts, mono_ns: self.mono_ns })
    }
}

fn parse_head(line: &[u8]) -> Option<Head> {
    serde_json::from_slice::<Head>(line).ok()
}

/// Makes the file end on a complete, valid line.
///
/// A last line without newline that is still a valid record gets its newline back.
/// Otherwise a partial or invalid last line is truncated (repeated for a few lines).
pub(crate) fn repair_tail(path: &Path) -> io::Result<TailRepair> {
    let mut f = OpenOptions::new().read(true).write(true).open(path)?;
    let mut len = f.metadata()?.len();
    let mut out = TailRepair::default();
    let mut changed = false;
    for _ in 0..MAX_TAIL_REPAIRS {
        if len == 0 {
            break;
        }
        let tail = last_line(&mut f, len)?;
        if let Some(head) = tail.bytes.as_deref().and_then(parse_head) {
            if !tail.has_newline {
                f.seek(SeekFrom::End(0))?;
                f.write_all(b"\n")?;
                changed = true;
            }
            out.last_seq = Some(head.seq);
            out.last = head.time();
            break;
        }
        f.set_len(tail.start)?;
        out.truncated_bytes += len - tail.start;
        len = tail.start;
        changed = true;
    }
    if changed {
        f.sync_all()?;
    }
    Ok(out)
}

struct Tail {
    start: u64,
    /// `None` when the line is too long to be valid.
    bytes: Option<Vec<u8>>,
    has_newline: bool,
}

fn read_at(f: &mut File, pos: u64, buf: &mut [u8]) -> io::Result<()> {
    f.seek(SeekFrom::Start(pos))?;
    f.read_exact(buf)
}

/// Finds the last line in `[0, len)`.
fn last_line(f: &mut File, len: u64) -> io::Result<Tail> {
    let mut b = [0u8; 1];
    read_at(f, len - 1, &mut b)?;
    let has_newline = b[0] == b'\n';
    let end = if has_newline { len - 1 } else { len };
    const CHUNK: u64 = 64 * 1024;
    let mut pos = end;
    let mut chunk = vec![0u8; CHUNK as usize];
    let start = loop {
        if pos == 0 {
            break 0;
        }
        let n = CHUNK.min(pos);
        pos -= n;
        let buf = &mut chunk[..n as usize];
        read_at(f, pos, buf)?;
        if let Some(i) = buf.iter().rposition(|&c| c == b'\n') {
            break pos + i as u64 + 1;
        }
    };
    let bytes = if end - start <= MAX_TAIL_LINE {
        let mut v = vec![0u8; (end - start) as usize];
        read_at(f, start, &mut v)?;
        Some(v)
    } else {
        None
    };
    Ok(Tail { start, bytes, has_newline })
}

/// Last valid line of a (possibly compressed) file, scanning it from the start.
fn last_head_scan(path: &Path, gz: bool) -> Option<Head> {
    let mut r = open_lines(path, gz).ok()?;
    let mut last = None;
    while let Ok(Some(line)) = r.next_line() {
        if let Line::Ok(b) = line
            && let Some(h) = parse_head(b)
        {
            last = Some(h);
        }
    }
    last
}

/// Result of [`recover_session`].
#[derive(Debug, Default)]
pub(crate) struct Recovered {
    pub next_seq: u64,
    /// Newest day that has a file (writing continues there if the clock is behind).
    pub last_day: Option<NaiveDate>,
    /// Uncompressed files of days before `today` (to gzip in the background).
    pub old_files: Vec<PathBuf>,
    pub truncated_bytes: u64,
    /// The clocks of the line with the highest `seq` (ties: the latest `ts`) among the last lines
    /// of the files read: the end of the previous run. Not the latest `ts`: after a clock step
    /// back, an older file can hold a later `ts` than the line written last.
    pub last: Option<LineTime>,
}

/// Repairs all stream files of `dir` and finds where `seq` continues.
pub(crate) fn recover_session(dir: &Path, today: NaiveDate) -> io::Result<Recovered> {
    remove_temp_files(dir);
    let files = list_stream_files(dir)?;
    let mut out = Recovered::default();
    let mut max_seq: Option<u64> = None;
    // (seq, ts) of the line written last: the tuple order takes the highest seq, then the latest ts.
    let mut last_line: Option<(u64, Option<LineTime>)> = None;
    // Last seq of a .gz is needed only when its .jsonl sibling still exists (crash during
    // compression) or when it is the newest .gz of its stream (where seq continues).
    // Scanning every old day on each start would make startup time grow with session length.
    let mut gz_last: HashMap<PathBuf, Option<u64>> = HashMap::new();
    let plain_paths: std::collections::HashSet<&Path> = files.iter().filter(|f| !f.gz).map(|f| f.path.as_path()).collect();
    let mut newest_gz: HashMap<crate::model::Stream, &StreamFile> = HashMap::new();
    for f in files.iter().filter(|f| f.gz) {
        newest_gz.insert(f.stream, f); // files are sorted by day
    }
    for f in files.iter().filter(|f| f.gz) {
        let sib = jsonl_sibling(f);
        let newest = newest_gz.get(&f.stream).is_some_and(|n| n.path == f.path);
        if !newest && !plain_paths.contains(sib.as_path()) {
            continue;
        }
        let head = last_head_scan(&f.path, true);
        let s = head.as_ref().map(|h| h.seq);
        last_line = last_line.max(head.map(|h| (h.seq, h.time())));
        max_seq = max_seq.max(s);
        gz_last.insert(sib, s);
    }
    let mut plain: Vec<&StreamFile> = Vec::new();
    for f in files.iter().filter(|f| !f.gz) {
        let rep = match repair_tail(&f.path) {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(path = %journal_path(&f.path), error = %journal_error(&f.path, &e), "store: cannot repair file");
                continue;
            }
        };
        if rep.truncated_bytes > 0 {
            tracing::warn!(
                path = %journal_path(&f.path),
                bytes = rep.truncated_bytes,
                "store: truncated partial or invalid tail after crash"
            );
            out.truncated_bytes += rep.truncated_bytes;
        }
        if let Some(g) = gz_last.get(&f.path) {
            // Both exist: a crash hit between rename of the .gz and removal of the .jsonl.
            if (rep.last_seq.is_none() || rep.last_seq <= *g) && remove_copy(&f.path) {
                continue;
            }
        }
        max_seq = max_seq.max(rep.last_seq);
        last_line = last_line.max(rep.last_seq.map(|s| (s, rep.last)));
        plain.push(f);
    }
    out.last = last_line.and_then(|(_, time)| time);
    out.next_seq = max_seq.map_or(0, |s| s.saturating_add(1));
    // A day file ahead of today is from a clock step forward: not continued, compressed (task 0497 f2).
    out.last_day = files.iter().map(|f| f.day).filter(|d| !is_step(today, *d)).max();
    let current = out.last_day.map_or(today, |d| d.max(today));
    out.old_files = plain.into_iter().filter(|f| f.day < current || is_step(today, f.day)).map(|f| f.path.clone()).collect();
    Ok(out)
}

/// Removes the plain day file `path` when its `.gz` is whole and has every line of it (task 0802).
/// Else it stays, and the compression puts the lines of both files together. It also stays while
/// a compression that outlived its store holds it: that one removes the file by its name, so a
/// new file of the writer must not be there.
fn remove_copy(path: &Path) -> bool {
    let removed = claim(path).and_then(|held| {
        let copy = held.is_some() && is_copy(path)?;
        if copy {
            tracing::info!(path = %journal_path(path), "store: removing day file already in .gz");
            fs::remove_file(path)?;
        }
        Ok(copy)
    });
    removed.unwrap_or_else(|e| {
        tracing::warn!(path = %journal_path(path), error = %journal_error(path, &e), "store: cannot remove duplicate");
        false
    })
}

/// True when `day` is more than [`STEP_DAYS`] after `today`: its day file is from a clock step
/// forward, not a day that ended a moment ago.
pub(crate) fn is_step(today: NaiveDate, day: NaiveDate) -> bool {
    today.checked_add_days(chrono::Days::new(STEP_DAYS)).is_some_and(|limit| day > limit)
}

fn jsonl_sibling(gz: &StreamFile) -> PathBuf {
    gz.path.with_extension("")
}

/// Removes `*.tmp` files left by an interrupted atomic write or compression. The temporary file
/// of a compression goes in two cases: this call has the claim on its day file, or the day file is
/// not there. The second case is safe: a compression has its day file open and claimed before it
/// makes the temporary file, and it removes the day file only after the rename of the temporary
/// file (`compress_observed`). So no compression uses a temporary file without a day file. It stays
/// when a compression holds the claim, and when the claim gives another error: then nothing proves
/// that no compression runs (task 0297). The next open tries again. For `evidence/` too, after the
/// bundle jobs of the session (`evidence::index::remove_temp_files`).
pub(crate) fn remove_temp_files(dir: &Path) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "tmp") && e.file_type().is_ok_and(|t| t.is_file()) {
            // Held over the removal, so no compression starts on the file meanwhile.
            let _claim = match source_of_tmp(&p).map(|src| claim(&src)) {
                None => None, // not of a compression: only the owner of the data dir lock writes it
                Some(Ok(Some(c))) => Some(c),
                Some(Ok(None)) => continue,
                Some(Err(e)) if e.kind() == io::ErrorKind::NotFound => None,
                Some(Err(e)) => {
                    tracing::warn!(path = %journal_path(&p), error = %journal_error(&p, &e), "store: cannot lock the day file of a temp file, temp file kept");
                    continue;
                }
            };
            match fs::remove_file(&p) {
                Ok(()) => tracing::info!(path = %journal_path(&p), "store: removed leftover temp file"),
                Err(e) => {
                    tracing::warn!(path = %journal_path(&p), error = %journal_error(&p, &e), "store: cannot remove temp file")
                }
            }
        }
    }
}

/// Heartbeat of this session (a new session has none: its gap is not measurable and
/// a gap of another session must not be reported as this session's downtime).
pub(crate) fn latest_heartbeat(session_dir: &Path) -> Option<Heartbeat> {
    super::read::read_json_file::<Heartbeat>(&session_dir.join(HEARTBEAT_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(seq: u64) -> String {
        format!("{{\"v\":1,\"seq\":{seq}}}\n")
    }

    #[test]
    fn repair_truncates_partial_line() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.jsonl");
        fs::write(&p, format!("{}{}{{\"v\":1,\"se", line(1), line(2))).unwrap();
        let r = repair_tail(&p).unwrap();
        assert_eq!(r.last_seq, Some(2));
        assert_eq!(r.truncated_bytes, 10);
        assert_eq!(fs::read_to_string(&p).unwrap(), format!("{}{}", line(1), line(2)));
    }

    #[test]
    fn repair_truncates_invalid_lines_and_nul_tail() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.jsonl");
        let mut data = format!("{}garbage\n", line(5)).into_bytes();
        data.extend_from_slice(&[0u8; 100]);
        fs::write(&p, &data).unwrap();
        let r = repair_tail(&p).unwrap();
        assert_eq!(r.last_seq, Some(5));
        assert_eq!(fs::read_to_string(&p).unwrap(), line(5));
    }

    #[test]
    fn repair_restores_missing_newline_of_valid_line() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.jsonl");
        fs::write(&p, "{\"seq\":9}").unwrap();
        let r = repair_tail(&p).unwrap();
        assert_eq!(r, TailRepair { last_seq: Some(9), last: None, truncated_bytes: 0 });
        assert_eq!(fs::read_to_string(&p).unwrap(), "{\"seq\":9}\n");
    }

    #[test]
    fn repair_long_line_without_newline_in_chunks() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.jsonl");
        let mut data = line(3).into_bytes();
        data.extend(std::iter::repeat_n(b'a', 200_000));
        fs::write(&p, &data).unwrap();
        let r = repair_tail(&p).unwrap();
        assert_eq!(r.last_seq, Some(3));
        assert_eq!(r.truncated_bytes, 200_000);
    }

    #[test]
    fn empty_and_all_garbage_files() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.jsonl");
        fs::write(&p, "").unwrap();
        assert_eq!(repair_tail(&p).unwrap(), TailRepair::default());
        fs::write(&p, "junk").unwrap();
        let r = repair_tail(&p).unwrap();
        assert_eq!(r.last_seq, None);
        assert_eq!(fs::metadata(&p).unwrap().len(), 0);
    }
}
