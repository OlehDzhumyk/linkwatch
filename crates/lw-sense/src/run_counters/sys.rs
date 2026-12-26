//! The file reads of the counters on Linux (`/proc`, `/sys`); a number in a file is read by
//! `link::read_u64`. The pair for the other systems is `sys_other.rs`.

use std::path::Path;

/// This system has the files of the packet counters, the levels and the settings. One of them can still be absent.
pub(super) const BUILT: bool = true;

pub(super) fn text(file: &Path) -> Option<String> {
    read(file).ok()
}

/// As [`text`], with the cause when there is no text.
pub(super) fn read(file: &Path) -> std::io::Result<String> {
    #[cfg(test)]
    READS.with_borrow_mut(|reads| reads.push(file.to_path_buf()));
    std::fs::read_to_string(file)
}

#[cfg(test)]
thread_local! {
    /// The files that this thread read, for the tests that count the reads.
    pub(super) static READS: std::cell::RefCell<Vec<std::path::PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The names in a directory.
pub(super) fn names(dir: &Path) -> std::io::Result<Vec<String>> {
    Ok(std::fs::read_dir(dir)?.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect())
}

/// The device number (major, minor) of the file system with `path`.
pub(super) fn device(path: &Path) -> std::io::Result<(u32, u32)> {
    let dev = std::os::unix::fs::MetadataExt::dev(&std::fs::metadata(path)?);
    Ok((libc::major(dev), libc::minor(dev)))
}

/// The source is there, also when its read gives an error.
pub(super) fn exists(file: &Path) -> bool {
    file.exists()
}

pub(super) fn is_dir(dir: &Path) -> bool {
    dir.is_dir()
}
