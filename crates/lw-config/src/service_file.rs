//! The files that only the service writes in the data directory (`web-guests.toml`, `web-home.toml`):
//! one reader and one writer. No error text holds a value from a file.

use std::io::{Read as _, Write as _};
use std::path::Path;

/// The mode the writer sets: only the service user may read these files.
pub const FILE_MODE: u32 = 0o600;

/// What the reader found.
pub(crate) enum FileText {
    Missing,
    Text(String),
    Bad(String),
    /// This user may not read it (the service user owns it; run as root).
    NoAccess(String),
}

/// Reads at most `max` bytes of a regular file that no other user can change. `holds` names what
/// another user could change.
pub(crate) fn read(path: &Path, max: u64, holds: &str) -> FileText {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return FileText::Missing,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return FileText::NoAccess(format!("cannot read {}: permission denied", path.display()));
        }
        Err(e) => return FileText::Bad(format!("cannot read {}: {e}", path.display())),
    };
    if let Err(m) = check_mode(&file, path, holds) {
        return FileText::Bad(m);
    }
    let mut text = String::new();
    if let Err(e) = file.take(max + 1).read_to_string(&mut text) {
        return FileText::Bad(format!("cannot read {}: {e}", path.display()));
    }
    if text.len() as u64 > max {
        return FileText::Bad(format!("{} is larger than {max} bytes", path.display()));
    }
    FileText::Text(text)
}

/// A regular file that no other user can change: another writer could add access.
fn check_mode(file: &std::fs::File, path: &Path, holds: &str) -> Result<(), String> {
    let meta = file.metadata().map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o022 != 0 {
            return Err(format!("{} has mode {mode:04o}: other users can change {holds}", path.display()));
        }
    }
    #[cfg(not(unix))]
    let _ = holds;
    Ok(())
}

/// Writes `text` to `path` in one step: the temporary file `.<name>.new` with mode [`FILE_MODE`] in the
/// same directory, `fsync`, `rename`, `fsync` of the directory. A temporary file from a crash is
/// replaced; the reader never looks at it.
pub(crate) fn write(path: &Path, text: &str) -> Result<(), String> {
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = dir.join(format!(".{name}.new"));
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, FILE_MODE);
    let result = (|| {
        let mut f = opts.open(&tmp)?;
        #[cfg(unix)]
        f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(FILE_MODE))?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {e}", path.display()));
    }
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// A TOML error without the value or the key: an unknown key can be a pasted secret. `keys` says
/// where the keys of the file are listed.
pub(crate) fn toml_error(e: &toml::de::Error, keys: &str) -> String {
    let msg = e.message();
    if msg.starts_with("unknown field") {
        format!("unknown key ({keys})")
    } else if msg.starts_with("missing field") {
        "a key is missing".into()
    } else if msg.starts_with("duplicate") {
        "duplicate key".into()
    } else {
        "not valid TOML for this file".into()
    }
}

/// `len` lower-case hex characters: a hash or the start of one.
pub(crate) fn lower_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A date in exactly the form that the service writes (YYYY-MM-DD).
pub(crate) fn date_ok(s: &str) -> bool {
    const FORM: &str = "%Y-%m-%d";
    chrono::NaiveDate::parse_from_str(s, FORM).is_ok_and(|d| d.format(FORM).to_string() == s)
}
