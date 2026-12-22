//! Files of the CVE check: reads with a size limit, and writes in one step.

use flate2::Compression;
use flate2::bufread::GzDecoder;
use flate2::write::GzEncoder;
use std::ffi::OsStr;
use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// A temporary file of this age belongs to a writer that crashed: a write takes seconds.
const TEMPORARY_MAX_AGE: Duration = Duration::from_secs(3600);

/// Who can read a new file.
#[derive(Clone, Copy)]
pub(super) enum Access {
    /// Mode 0640, as the other files that a command writes into the data directory.
    Service,
    /// Mode 0644: public records that a person copies to another host, often as root.
    Everyone,
}

impl Access {
    #[cfg(unix)]
    fn mode(self) -> u32 {
        match self {
            Self::Service => 0o640,
            Self::Everyone => 0o644,
        }
    }
}

/// The bytes of `path`. `None`: there is no such file. A link, a pipe or a device is refused, and so
/// is a file above `max` bytes.
pub(super) fn read_file(path: &Path, max: usize) -> io::Result<Option<Vec<u8>>> {
    let limit = u64::try_from(max).unwrap_or(u64::MAX);
    let before = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    // Before the open, because the open of a pipe waits for a writer.
    if !before.is_file() {
        return Err(refused("it is not a plain file"));
    }
    if before.len() > limit {
        return Err(refused("it is too large"));
    }
    let file = File::open(path)?;
    if !is_same(&before, &file.metadata()?) {
        return Err(refused("it changed during the read"));
    }
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() > max { Err(refused("it is too large")) } else { Ok(Some(bytes)) }
}

fn refused(why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, why)
}

pub(super) fn pack(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes)?;
    encoder.finish()
}

/// The content of a gzip file, at most `max` bytes.
pub(super) fn unpack(packed: &[u8], max: usize) -> io::Result<Vec<u8>> {
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    let mut bytes = Vec::new();
    GzDecoder::new(packed).take(limit).read_to_end(&mut bytes)?;
    if bytes.len() > max { Err(refused("its content is too large")) } else { Ok(bytes) }
}

/// Makes the folder `dir` when it is absent, and gives it the owner of its parent. A link is refused.
/// The owner is set also on a folder that exists: a command of root can stop between the two steps.
pub(super) fn make_dir(dir: &Path) -> io::Result<()> {
    if !is_folder(dir)? {
        match new_dir(dir) {
            // Another check made it a moment ago.
            Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
            _ => {}
        }
    }
    give_owner_of_parent(dir)
}

/// `false`: nothing is there. A link or a file at the place of the folder is an error.
pub(super) fn is_folder(dir: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(dir) {
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(_) => Err(refused("the folder is a link or a file")),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Replaces `path` in one step: `fill` writes a new file beside it, then a rename.
pub(super) fn replace_file(path: &Path, access: Access, fill: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let name = path.file_name().ok_or_else(|| refused("the path has no file name"))?;
    let dir = path.parent().filter(|dir| !dir.as_os_str().is_empty()).unwrap_or(Path::new("."));
    remove_old_temporary(dir, name);
    let (temporary, mut file) = new_temporary(dir, name)?;
    let written = fill(&mut file)
        .and_then(|()| set_access(&file, dir, access))
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temporary, path));
    if let Err(e) = written {
        // The first error is the one to report.
        let _ = fs::remove_file(&temporary);
        return Err(e);
    }
    // The new file is in place. Without this step a power cut can bring the old one back.
    let _ = File::open(dir).and_then(|dir| dir.sync_all());
    Ok(())
}

/// A new file with a name that no other writer has, in this process or in another one.
fn new_temporary(dir: &Path, name: &OsStr) -> io::Result<(std::path::PathBuf, File)> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    const TRIES: u32 = 100;
    for _ in 0..TRIES {
        let mut own = OsStr::new(".").to_os_string();
        own.push(name);
        own.push(format!(".{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let path = dir.join(own);
        match new_file(&path) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
            Ok(file) => return Ok((path, file)),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Removes the temporary files of `name` that a crash left. A problem here does not stop the write.
fn remove_old_temporary(dir: &Path, name: &OsStr) {
    let Some(prefix) = name.to_str().map(|name| format!(".{name}.")) else { return };
    let is_temporary = |file: &OsStr| {
        let numbers = file.to_str().and_then(|file| file.strip_prefix(&prefix)?.strip_suffix(".tmp")?.split_once('-'));
        numbers.is_some_and(|(pid, n)| pid.parse::<u32>().is_ok() && n.parse::<u32>().is_ok())
    };
    for entry in fs::read_dir(dir).into_iter().flatten().flatten().filter(|entry| is_temporary(&entry.file_name())) {
        let age = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|time| time.elapsed().ok());
        if age.is_some_and(|age| age > TEMPORARY_MAX_AGE) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(unix)]
fn is_same(a: &Metadata, b: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

#[cfg(not(unix))]
fn is_same(_: &Metadata, _: &Metadata) -> bool {
    true
}

#[cfg(unix)]
fn new_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o750).create(dir)
}

#[cfg(not(unix))]
fn new_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir(dir)
}

/// Only for this user until [`set_access`].
#[cfg(unix)]
fn new_file(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)
}

#[cfg(not(unix))]
fn new_file(path: &Path) -> io::Result<File> {
    fs::OpenOptions::new().write(true).create_new(true).open(path)
}

/// The folder gets the owner of its parent. The change is on the open folder, never by path: the
/// parent belongs to the service user, who could put a link there. An open folder that is still at
/// `dir`, and not behind a link, is ours.
#[cfg(unix)]
fn give_owner_of_parent(dir: &Path) -> io::Result<()> {
    let parent = dir.parent().ok_or_else(|| refused("the folder has no parent"))?;
    let open = File::open(dir)?;
    if !is_folder(dir)? || !is_same(&open.metadata()?, &fs::symlink_metadata(dir)?) {
        return Err(refused("the folder changed"));
    }
    give_owner(&open, parent)
}

#[cfg(not(unix))]
fn give_owner_of_parent(_: &Path) -> io::Result<()> {
    Ok(())
}

/// The mode, and the owner of `dir`: the service must read what a command of root wrote.
#[cfg(unix)]
fn set_access(file: &File, dir: &Path, access: Access) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    give_owner(file, dir)?;
    file.set_permissions(fs::Permissions::from_mode(access.mode()))
}

#[cfg(not(unix))]
fn set_access(_: &File, _: &Path, _: Access) -> io::Result<()> {
    Ok(())
}

/// Without the right to change the owner, the file stays with the writer.
#[cfg(unix)]
fn give_owner(file: &File, dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, fchown};
    let dir = fs::metadata(dir)?;
    match fchown(file, Some(dir.uid()), Some(dir.gid())) {
        Err(e) if e.kind() != ErrorKind::PermissionDenied => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
