//! Gzip of finished day files.
//!
//! Procedure: write `<name>.jsonl.gz.tmp` with every line of the day, fsync, read it back, rename it
//! over `<name>.jsonl.gz`, fsync the directory, then delete the `.jsonl`. If any step fails the
//! original files stay. After a stop at any step the next open does the rest (`recover`).
//!
//! When the day has a `.gz` already (a stop before the delete, or a new plain file after a
//! restart on the same day), its lines and those of the `.jsonl` go into the new file, each one
//! time ([`merge`]). A damaged `.gz` gives the lines that can be read; the journal says what was
//! dropped (task 0802). A line longer than `read::MAX_LINE`, which no reader takes, stays when the day
//! has no `.gz` yet. When two files are joined it is dropped, and the journal gives the count.

use crate::read::MAX_LINE;
use crate::session_id::journal_path;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use flate2::{Compression, CrcWriter};
use merge::{Merged, OldGz, merge};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

mod merge;

/// A point inside one compression, where a test can hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The temporary file exists and is empty.
    Created,
    /// The temporary file is complete, not read back and not renamed yet.
    Written,
    /// The temporary file was read back and is not renamed yet.
    ReadBack,
    /// The new `.gz` is in place and the `.jsonl` is still there.
    Renamed,
}

/// Compresses `src` (a `.jsonl` file) into `src.gz` and removes `src`.
pub(crate) fn compress_file(src: &Path) -> io::Result<PathBuf> {
    compress_observed(src, &|_| {})
}

/// [`compress_file`] that tells `at` which [`Stage`] it reached.
pub(crate) fn compress_observed(src: &Path, at: &dyn Fn(Stage)) -> io::Result<PathBuf> {
    let gz = gz_path(src);
    let old = OldGz::read(&gz)?;
    let in_gz = match &old {
        Some(old) => old.holds_all(src)?,
        None => false,
    };
    if !in_gz {
        let tmp = tmp_path(&gz);
        if let Err(e) = replace_gz(src, &gz, &tmp, old, at) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    }
    if let Some(dir) = gz.parent() {
        super::sync_dir(dir);
    }
    at(Stage::Renamed);
    fs::remove_file(src)?;
    Ok(gz)
}

/// Whether `src` is a copy that a stopped compression left, or an empty file: its `.gz` is whole and
/// has every line of it.
pub(crate) fn is_copy(src: &Path) -> io::Result<bool> {
    OldGz::read(&gz_path(src))?.map_or(Ok(false), |old| old.holds_all(src))
}

/// Puts a `.gz` with every line of `src` and of the old `.gz` in the place of `gz`.
fn replace_gz(src: &Path, gz: &Path, tmp: &Path, old: Option<OldGz>, at: &dyn Fn(Stage)) -> io::Result<()> {
    let damage = old.as_ref().and_then(|o| o.damage.as_ref()).map(ToString::to_string);
    let old_bytes = fs::metadata(gz).map_or(0, |m| m.len());
    let (written, merged) = write_gz(tmp, at, |out| match old {
        Some(old) => merge(gz, src, old, out),
        None => io::copy(&mut File::open(src)?, out).map(|_| Merged::default()),
    })?;
    at(Stage::Written);
    if read_back(tmp)? != written {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "the new .gz does not read back as it was written"));
    }
    at(Stage::ReadBack);
    fs::rename(tmp, gz)?;
    log_dropped(gz, old_bytes, damage.as_deref(), &merged);
    Ok(())
}

/// Says in the journal what the new `.gz` does not have.
fn log_dropped(gz: &Path, old_bytes: u64, damage: Option<&str>, merged: &Merged) {
    if let Some(damage) = damage {
        tracing::warn!(
            path = %journal_path(gz),
            damage,
            old_bytes,
            lines_only_there = merged.only_in_gz,
            unreadable_lines = merged.unreadable,
            "store: damaged .gz of a day replaced: the new one also has its readable lines, the rest of it is dropped"
        );
    }
    if merged.too_long_plain + merged.too_long_gz > 0 {
        tracing::warn!(
            path = %journal_path(gz),
            in_plain_file = merged.too_long_plain,
            in_old_gz = merged.too_long_gz,
            max_bytes = MAX_LINE,
            "store: dropped lines that are too long for each reader while the two files of a day were joined"
        );
    }
}

/// The CRC-32 and the length of uncompressed data.
type Digest = (u32, u32);

/// Writes a gzip file at `tmp` with what `fill` writes, and fsyncs it.
fn write_gz<T>(
    tmp: &Path,
    at: &dyn Fn(Stage),
    fill: impl FnOnce(&mut CrcWriter<GzEncoder<BufWriter<File>>>) -> io::Result<T>,
) -> io::Result<(Digest, T)> {
    let out = BufWriter::with_capacity(64 * 1024, File::create(tmp)?);
    at(Stage::Created);
    let mut enc = CrcWriter::new(GzEncoder::new(out, Compression::new(6)));
    let filled = fill(&mut enc)?;
    let digest = (enc.crc().sum(), enc.crc().amount());
    let mut out = enc.into_inner().finish()?;
    out.flush()?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok((digest, filled))
}

/// The digest of all lines of the gzip file `gz`; an error when it is not whole.
fn read_back(gz: &Path) -> io::Result<Digest> {
    let mut out = CrcWriter::new(io::sink());
    io::copy(&mut MultiGzDecoder::new(BufReader::new(File::open(gz)?)), &mut out)?;
    Ok((out.crc().sum(), out.crc().amount()))
}

/// `samples-20260101.jsonl` -> `samples-20260101.jsonl.gz`.
pub(crate) fn gz_path(src: &Path) -> PathBuf {
    let mut s = src.as_os_str().to_owned();
    s.push(".gz");
    PathBuf::from(s)
}

fn tmp_path(gz: &Path) -> PathBuf {
    let mut s = gz.as_os_str().to_owned();
    s.push(".tmp");
    PathBuf::from(s)
}

/// The `.jsonl` that a compression's temporary file `tmp` is made from.
pub(crate) fn source_of_tmp(tmp: &Path) -> Option<PathBuf> {
    tmp.to_str()?.strip_suffix(".gz.tmp").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn compress_and_append_member() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("events-20260101.jsonl");
        fs::write(&src, b"one\n").unwrap();
        let gz = compress_file(&src).unwrap();
        assert!(!src.exists());
        fs::write(&src, b"two\n").unwrap();
        compress_file(&src).unwrap();
        let mut s = String::new();
        MultiGzDecoder::new(File::open(&gz).unwrap()).read_to_string(&mut s).unwrap();
        assert_eq!(s, "one\ntwo\n");
        assert!(!tmp_path(&gz).exists());
    }

    #[test]
    fn missing_source_keeps_nothing_broken() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("events-20260101.jsonl");
        assert!(compress_file(&src).is_err());
        assert!(!gz_path(&src).exists());
        assert!(!tmp_path(&gz_path(&src)).exists());
    }
}
