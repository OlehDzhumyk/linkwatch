//! The key file of the web UI (docs/design/home-mode.md §4, ADR 0021; version 1: ADR 0017):
//! `<data_dir>/web-guests.toml`, written by the service only. Each entry is the key of one browser
//! with its kind (`host`, `full` or `view`). Anything that the reader does not know makes the whole
//! file bad, and a bad file gives no access. The file holds only SHA-256 hashes of the keys, never a
//! key. No error message holds a value from the file.

mod format;

pub use crate::service_file::FILE_MODE;
pub use format::{parse, render};

use crate::service_file::{self, FileText, date_ok, lower_hex};
use chrono::NaiveDateTime;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The file name in the data directory.
pub const GUESTS_FILE: &str = "web-guests.toml";

/// Most `host` keys. Reason: one host has few browsers; each `web open` in a private window makes one.
pub const MAX_HOST_KEYS: usize = 4;

/// Most `full` and `view` keys together. Reason: a home has few devices, but each private window
/// that signs in makes a key; an approval above the limit is refused (409), so a forgotten list
/// cannot grow without end.
pub const MAX_OTHER_KEYS: usize = 36;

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
    /// Equal to `created`: no end date yet. The service gives one at its first synced clock.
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

/// Whether `s` is a time in exactly the form that the service writes.
fn time_ok(s: &str) -> bool {
    NaiveDateTime::parse_from_str(s, TIME_FORM).is_ok_and(|t| t.format(TIME_FORM).to_string() == s)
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

/// Reads the file at `path`. The entries of a version 1 file have no end date yet.
pub fn read(path: &Path) -> GuestsRead {
    match service_file::read(path, MAX_FILE_BYTES, "the guest list") {
        FileText::Missing => GuestsRead::Missing,
        FileText::Bad(why) => GuestsRead::Bad(why),
        FileText::NoAccess(why) => GuestsRead::NoAccess(why),
        FileText::Text(text) => match parse(&text) {
            Ok(f) => GuestsRead::Good(f),
            Err(m) => GuestsRead::Bad(format!("{}: {m}", path.display())),
        },
    }
}

/// Writes the list to `path` in one step, mode [`FILE_MODE`]. A list that breaks a rule of
/// [`validate`] is refused, so the writer never makes a file that the reader calls bad.
pub fn write(path: &Path, file: &GuestsFile) -> Result<(), String> {
    validate(file)?;
    service_file::write(path, &render(file))
}
