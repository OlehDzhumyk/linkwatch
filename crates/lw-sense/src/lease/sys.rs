//! The lease file reads of Linux, each with a bound. The pair for the other systems is
//! `sys_other.rs`.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The files of `dir` with a `wanted` name, from its first `max` names.
pub(super) fn entries(dir: &Path, max: usize, wanted: impl Fn(&str) -> bool) -> io::Result<Vec<PathBuf>> {
    let found = std::fs::read_dir(dir)?.take(max).filter_map(Result::ok);
    Ok(found.filter(|e| e.file_name().to_str().is_some_and(&wanted)).map(|e| e.path()).collect())
}

/// The time of the last write and the size of a regular file.
pub(super) fn state(path: &Path) -> io::Result<(SystemTime, u64)> {
    let meta = std::fs::metadata(path)?;
    // A pipe or a device could block the read.
    if !meta.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok((meta.modified()?, meta.len()))
}

/// The last `max` bytes of the file, which has the size `len`.
pub(super) fn tail(path: &Path, len: u64, max: u64) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(len.saturating_sub(max)))?;
    let mut bytes = Vec::new();
    file.take(max).read_to_end(&mut bytes)?;
    Ok(bytes)
}
