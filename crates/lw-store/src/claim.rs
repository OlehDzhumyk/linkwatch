//! The claim on a day file: an exclusive flock on the `.jsonl` while it is compressed.
//!
//! `close` waits for the running compression with a time limit, then releases the data
//! directory lock. A new open of the session must not write the temporary file of a
//! compression that goes on, nor remove it. The flock holds between stores of one process
//! and between processes, and the kernel releases it when its process dies.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// Held until dropped.
pub(crate) type Claim = fd_lock::RwLock<File>;

/// Claims `src` without waiting. `None`: another compression holds it.
pub(crate) fn claim(src: &Path) -> io::Result<Option<Claim>> {
    let mut lock = fd_lock::RwLock::new(File::open(src)?);
    match lock.try_write() {
        // The flock stays until the file is closed, as in `take_lock`.
        Ok(guard) => std::mem::forget(guard),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
        Err(e) => return Err(e),
    }
    Ok(Some(lock))
}

/// One queued compression: `compress` runs only while this call holds the claim on `src`.
/// A file that another compression holds is left to it; if that one fails, the file stays
/// plain and the next open finds it.
pub(crate) fn compress_claimed(src: &Path, compress: &dyn Fn(&Path) -> io::Result<PathBuf>) {
    let _claim = match claim(src) {
        Ok(Some(c)) => c,
        Ok(None) => {
            tracing::info!(path = %src.display(), "store: an earlier compression of this file still runs");
            return;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return, // an earlier one finished
        Err(e) => {
            tracing::warn!(path = %src.display(), error = %e, "store: cannot lock day file, keeping original");
            return;
        }
    };
    // An earlier compression can remove the file between the open and the lock above.
    if !src.exists() {
        return;
    }
    match compress(src) {
        Ok(gz) => tracing::info!(path = %gz.display(), "store: compressed day file"),
        Err(e) => tracing::warn!(path = %src.display(), error = %e, "store: compression failed, keeping original"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recover::recover_session;
    use std::fs;

    /// Open removes the temporary file of a killed compression, not that of a running one.
    #[test]
    fn open_keeps_the_temporary_file_of_a_claimed_day_only() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("events-20260101.jsonl");
        let tmp = d.path().join("events-20260101.jsonl.gz.tmp");
        let today = chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        fs::write(&src, "{\"seq\":1}\n").unwrap();
        fs::write(&tmp, "half").unwrap();

        let held = claim(&src).unwrap();
        assert!(held.is_some() && claim(&src).unwrap().is_none(), "two claims on one file");
        recover_session(d.path(), today).unwrap();
        assert!(tmp.exists(), "removed under a running compression");

        drop(held);
        recover_session(d.path(), today).unwrap();
        assert!(!tmp.exists(), "a leftover stays");
    }
}
