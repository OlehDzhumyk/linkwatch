//! The claim on a day file: an exclusive flock on the `.jsonl` while it is compressed, or while
//! the writer appends to it (review 0497 r2 f1: a line written into a file under gzip is lost).
//!
//! `close` waits for the running compression with a time limit, then releases the data
//! directory lock. A new open of the session must not write the temporary file of a
//! compression that goes on, nor remove it. The flock holds between stores of one process
//! and between processes, and the kernel releases it when its process dies.

use crate::limits::CLAIM_POLL;
use crate::session_id::{journal_error, journal_path};
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Held until dropped.
pub(crate) type Claim = fd_lock::RwLock<File>;

/// Claims `src` without waiting. `None`: another compression holds it.
pub(crate) fn claim(src: &Path) -> io::Result<Option<Claim>> {
    try_claim(File::open(src)?)
}

/// Claims the day file `path` for appending; creates it when it is not there. Waits for a
/// compression that runs on it, at most `wait` (`limits::OPEN_COMPRESS_WAIT`); `None` after that
/// time. While the writer holds the claim, a compression of `path` leaves the file alone
/// (`compress_claimed`).
pub(crate) fn claim_for_append(path: &Path, wait: Duration) -> io::Result<Option<Claim>> {
    let until = Instant::now() + wait;
    loop {
        if let Some(c) = try_claim(OpenOptions::new().create(true).append(true).open(path)?)? {
            // The compression that held the lock removed this file: claim the new one.
            if path.exists() {
                return Ok(Some(c));
            }
            continue;
        }
        if Instant::now() >= until {
            return Ok(None);
        }
        std::thread::sleep(CLAIM_POLL);
    }
}

fn try_claim(file: File) -> io::Result<Option<Claim>> {
    let mut lock = fd_lock::RwLock::new(file);
    match lock.try_write() {
        // The flock stays until the file is closed, as in `take_lock`.
        Ok(guard) => std::mem::forget(guard),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
        Err(e) => return Err(e),
    }
    Ok(Some(lock))
}

/// One queued compression: `compress` runs only while this call holds the claim on `src`.
/// A file that another compression or the writer holds is left alone; it stays plain, and a later
/// close of the day or the next open compresses it.
pub(crate) fn compress_claimed(src: &Path, compress: &dyn Fn(&Path) -> io::Result<PathBuf>) {
    let _claim = match claim(src) {
        Ok(Some(c)) => c,
        Ok(None) => {
            tracing::info!(path = %journal_path(src), "store: the file is in use (writer or an earlier compression), not compressed now");
            return;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return, // an earlier one finished
        Err(e) => {
            tracing::warn!(path = %journal_path(src), error = %journal_error(src, &e), "store: cannot lock day file, keeping original");
            return;
        }
    };
    // An earlier compression can remove the file between the open and the lock above.
    if !src.exists() {
        return;
    }
    match compress(src) {
        Ok(gz) => tracing::info!(path = %journal_path(&gz), "store: compressed day file"),
        Err(e) => tracing::warn!(path = %journal_path(src), error = %journal_error(src, &e), "store: compression failed, keeping original"),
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

    /// Task 0297: an error of the claim does not prove that no compression runs, so the temporary
    /// file stays. A link to itself gives an error that is not "in use", also for root. A day file
    /// that is not there does prove it: its temporary file goes.
    #[test]
    fn open_keeps_a_temporary_file_on_a_claim_error_but_not_without_its_day_file() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        let d = tempfile::tempdir().unwrap();
        let tmp = |day: &str| d.path().join(format!("events-{day}.jsonl.gz.tmp"));
        fs::write(tmp("20260101"), "half").unwrap(); // the day file is not there
        #[cfg(unix)]
        {
            let src = d.path().join("events-20260102.jsonl");
            std::os::unix::fs::symlink(&src, &src).unwrap();
            fs::write(tmp("20260102"), "half").unwrap();
            assert!(claim(&src).is_err_and(|e| e.kind() != io::ErrorKind::NotFound));
        }
        fs::write(d.path().join("heartbeat.tmp"), "half").unwrap();
        recover_session(d.path(), today).unwrap();
        assert!(!tmp("20260101").exists(), "a leftover without its day file stays");
        #[cfg(unix)]
        assert!(tmp("20260102").exists(), "removed after a claim error");
        assert!(!d.path().join("heartbeat.tmp").exists(), "a leftover that is not of a compression stays");
    }
}
