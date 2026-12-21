//! The key file of the web UI (docs/design/home-mode.md §4, ADR 0021; version 1: ADR 0017):
//! `<data_dir>/web-guests.toml`, written by the service only. Each entry is the key of one browser
//! with its kind (`host`, `full` or `view`). Anything that the reader does not know makes the whole
//! file bad, and a bad file gives no access. The file holds only SHA-256 hashes of the keys, never a
//! key. No error message holds a value from the file.

mod format;

pub use format::{parse, render};

use chrono::{NaiveDate, NaiveDateTime};
use serde::Serialize;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

/// The file name in the data directory.
pub const GUESTS_FILE: &str = "web-guests.toml";

/// Most `host` keys. Reason: one host has few browsers; each `web open` in a private window makes one.
pub const MAX_HOST_KEYS: usize = 4;

/// Most `full` and `view` keys together. Reason: a home has few devices, but each private window
/// that signs in makes a key; an approval above the limit is refused (409), so a forgotten list
/// cannot grow without end.
pub const MAX_OTHER_KEYS: usize = 36;

/// The mode the writer sets: only the service user may read the hashes.
pub const FILE_MODE: u32 = 0o600;

/// Largest file the reader reads: 40 entries are about 16 KiB.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Length of `owner`: the first 16 hex characters of the SHA-256 of the owner token.
pub const OWNER_HEX_LEN: usize = 16;

/// Length of `secret_sha256`.
const HASH_HEX_LEN: usize = 64;

/// Longest `label`. Reason: the labels are short fixed texts ("Chrome, Android"); a longer one is
/// a raw user agent, which the file must not hold.
const MAX_LABEL_LEN: usize = 40;

/// The ways to a key (`made_by`).
const WAYS: [&str; 6] = ["access", "scan", "command", "token", "old_cookie", "open"];

/// The form of `created`, `expires` and `old_cookie_until` (UTC).
const TIME_FORM: &str = "%Y-%m-%dT%H:%M:%SZ";

/// The form of `last_used`.
const DATE_FORM: &str = "%Y-%m-%d";

/// What a key may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A browser on the measuring host itself.
    Host,
    Full,
    View,
}

/// The key of one browser, as the file holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Guest {
    pub name: String,
    pub kind: Kind,
    pub secret_sha256: String,
    pub created: String,
    pub expires: String,
    /// The day of the last use; None before the first recorded use.
    pub last_used: Option<String>,
    /// `access`, `scan`, `command`, `token`, `old_cookie` or `open`.
    pub made_by: String,
    /// The browser and the system, from a fixed list; None for an entry of a version 1 file.
    pub label: Option<String>,
    /// The name of the `full` key that approved this `view` key; None when the host approved it.
    pub approved_by: Option<String>,
}

/// What the file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestsFile {
    /// The first 16 hex of the SHA-256 of the owner token when the list was written.
    pub owner: String,
    /// Until when a cookie with the owner token counts; None until the clock is synced.
    pub old_cookie_until: Option<String>,
    /// A cookie with the owner token no longer counts, whatever the clock says.
    pub old_cookies_ended: bool,
    pub guests: Vec<Guest>,
}

/// What the reader found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestsRead {
    Missing,
    Good(GuestsFile),
    /// The text says why and never holds a value from the file.
    Bad(String),
    /// This user may not read it (the service user owns it; run as root).
    NoAccess(String),
}

/// The path of the file in `data_dir`.
pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(GUESTS_FILE)
}

/// The rule of a key name: 1 to 32 characters of `[a-z0-9-]`.
pub fn name_ok(name: &str) -> bool {
    (1..=32).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The list without the `full` key `name` and without the keys that it approved. Keys that the
/// host approved stay. No change when `name` is not a `full` key.
pub fn without_full(file: &GuestsFile, name: &str) -> GuestsFile {
    let mut out = file.clone();
    if file.guests.iter().any(|g| g.kind == Kind::Full && g.name == name) {
        out.guests.retain(|g| g.name != name && g.approved_by.as_deref() != Some(name));
    }
    out
}

fn lower_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Whether `s` is a time in exactly the form that the service writes.
fn time_ok(s: &str) -> bool {
    NaiveDateTime::parse_from_str(s, TIME_FORM).is_ok_and(|t| t.format(TIME_FORM).to_string() == s)
}

fn date_ok(s: &str) -> bool {
    NaiveDate::parse_from_str(s, DATE_FORM).is_ok_and(|d| d.format(DATE_FORM).to_string() == s)
}

/// The rules of a whole list: the owner fingerprint, the two limits, and the rules of each entry.
/// The reader and the writer both use it.
pub fn validate(file: &GuestsFile) -> Result<(), String> {
    if !lower_hex(&file.owner, OWNER_HEX_LEN) {
        return Err(format!("owner must be {OWNER_HEX_LEN} lower-case hex characters"));
    }
    if file.old_cookie_until.as_deref().is_some_and(|t| !time_ok(t)) {
        return Err("old_cookie_until must be a UTC time (YYYY-MM-DDThh:mm:ssZ)".into());
    }
    let host = file.guests.iter().filter(|g| g.kind == Kind::Host).count();
    let other = file.guests.len() - host;
    if host > MAX_HOST_KEYS {
        return Err(format!("at most {MAX_HOST_KEYS} host keys; the list has {host}"));
    }
    if other > MAX_OTHER_KEYS {
        return Err(format!("at most {MAX_OTHER_KEYS} full and view keys; the list has {other}"));
    }
    for (i, g) in file.guests.iter().enumerate() {
        validate_entry(g, i, &file.guests).map_err(|why| format!("credential {}: {why}", i + 1))?;
    }
    Ok(())
}

/// The rules of the entry `g` at `i` of `all`. Two entries with one hash are refused: one cookie
/// would have two kinds.
fn validate_entry(g: &Guest, i: usize, all: &[Guest]) -> Result<(), String> {
    let before = &all[..i];
    if !name_ok(&g.name) {
        return Err("name must be 1 to 32 characters of [a-z0-9-]".into());
    }
    if before.iter().any(|o| o.name == g.name) {
        return Err("the name is already used by another entry".into());
    }
    if !lower_hex(&g.secret_sha256, HASH_HEX_LEN) {
        return Err(format!("secret_sha256 must be {HASH_HEX_LEN} lower-case hex characters"));
    }
    if before.iter().any(|o| o.secret_sha256 == g.secret_sha256) {
        return Err("secret_sha256 is already used by another entry".into());
    }
    if !time_ok(&g.created) || !time_ok(&g.expires) {
        return Err("created and expires must be UTC times (YYYY-MM-DDThh:mm:ssZ)".into());
    }
    if g.last_used.as_deref().is_some_and(|d| !date_ok(d)) {
        return Err("last_used must be a date (YYYY-MM-DD)".into());
    }
    if !WAYS.contains(&g.made_by.as_str()) {
        return Err(format!("made_by must be one of {}", WAYS.join(", ")));
    }
    let label_ok = |l: &str| (1..=MAX_LABEL_LEN).contains(&l.len()) && l.bytes().all(|b| b == b' ' || b.is_ascii_graphic());
    if g.label.as_deref().is_some_and(|l| !label_ok(l)) {
        return Err(format!("label must be 1 to {MAX_LABEL_LEN} printable characters"));
    }
    match &g.approved_by {
        Some(_) if g.kind != Kind::View => Err("only a view key can have approved_by".into()),
        Some(by) if !all.iter().any(|o| o.kind == Kind::Full && o.name == *by) => {
            Err("approved_by must name a full key of the list".into())
        }
        _ => Ok(()),
    }
}

/// Reads the file at `path`. The entries of a version 1 file are imported at the time of the read.
pub fn read(path: &Path) -> GuestsRead {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return GuestsRead::Missing,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return GuestsRead::NoAccess(format!("cannot read {}: permission denied", path.display()));
        }
        Err(e) => return GuestsRead::Bad(format!("cannot read {}: {e}", path.display())),
    };
    if let Err(m) = check_mode(&file, path) {
        return GuestsRead::Bad(m);
    }
    let mut text = String::new();
    if let Err(e) = file.take(MAX_FILE_BYTES + 1).read_to_string(&mut text) {
        return GuestsRead::Bad(format!("cannot read {}: {e}", path.display()));
    }
    if text.len() as u64 > MAX_FILE_BYTES {
        return GuestsRead::Bad(format!("{} is larger than {MAX_FILE_BYTES} bytes", path.display()));
    }
    match parse(&text, chrono::Utc::now()) {
        Ok(f) => GuestsRead::Good(f),
        Err(m) => GuestsRead::Bad(format!("{}: {m}", path.display())),
    }
}

/// A regular file that no other user can change: another writer could add keys.
fn check_mode(file: &std::fs::File, path: &Path) -> Result<(), String> {
    let meta = file.metadata().map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o022 != 0 {
            return Err(format!("{} has mode {mode:04o}: other users can change the guest list", path.display()));
        }
    }
    Ok(())
}

/// Writes the list to `path` in one step (temporary file with mode [`FILE_MODE`] in the same
/// directory, `fsync`, `rename`, `fsync` of the directory). A list that breaks a rule of
/// [`validate`] is refused, so the writer never makes a file that the reader calls bad.
pub fn write(path: &Path, file: &GuestsFile) -> Result<(), String> {
    validate(file)?;
    let text = render(file);
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let tmp = dir.join(format!(".{GUESTS_FILE}.new"));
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
