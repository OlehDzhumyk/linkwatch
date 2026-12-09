//! The guest (view-only) credentials file (task 0443 step 3, docs/design/web-pairing.md §9,
//! ADR 0017): `<data_dir>/web-guests.toml`, written by the service only. The reader can never make
//! an owner: every entry must be `kind = "view"`, and anything it does not know makes the whole
//! file bad. The file holds only SHA-256 hashes of the guest secrets, never a secret. No error
//! message holds a value from the file.

use serde::{Deserialize, Serialize};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

/// The file name in the data directory.
pub const GUESTS_FILE: &str = "web-guests.toml";

/// The only format this version reads.
pub const FORMAT_VERSION: i64 = 1;

/// Most guest credentials. Reason: a home has few devices; a 21st approval is refused (409), so a
/// forgotten list cannot grow without end.
pub const MAX_GUESTS: usize = 20;

/// The mode the writer sets: only the service user may read the hashes.
pub const FILE_MODE: u32 = 0o600;

/// Largest file the reader reads: 20 entries are about 4 KiB.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Length of `owner`: the first 16 hex characters of the SHA-256 of the owner token.
pub const OWNER_HEX_LEN: usize = 16;

/// Length of `secret_sha256`.
const HASH_HEX_LEN: usize = 64;

/// The kind of every entry. Any other value makes the file bad.
const VIEW: &str = "view";

/// One guest credential.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guest {
    pub name: String,
    /// Always `view`; kept in the file so that a reader of another version sees the kind.
    pub kind: String,
    pub secret_sha256: String,
    pub created: String,
    /// `scan` or `command`.
    pub made_by: String,
}

impl Guest {
    /// A view credential.
    pub fn view(name: &str, secret_sha256: &str, created: &str, made_by: &str) -> Self {
        Self { name: name.into(), kind: VIEW.into(), secret_sha256: secret_sha256.into(), created: created.into(), made_by: made_by.into() }
    }
}

/// What the file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestsFile {
    /// The first 16 hex of the SHA-256 of the owner token when the list was written.
    pub owner: String,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileIn {
    #[serde(rename = "version")]
    _version: toml::Value,
    owner: String,
    #[serde(default)]
    credential: Vec<Guest>,
}

#[derive(Serialize)]
struct FileOut<'a> {
    version: i64,
    owner: &'a str,
    credential: &'a [Guest],
}

/// The path of the file in `data_dir`.
pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(GUESTS_FILE)
}

/// The rule of a guest name: 1 to 32 characters of `[a-z0-9-]`.
pub fn name_ok(name: &str) -> bool {
    (1..=32).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn lower_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The rules of a whole list: the owner fingerprint, at most [`MAX_GUESTS`] entries, unique names,
/// and each entry a view credential with a hash. The reader and the writer both use it.
pub fn validate(file: &GuestsFile) -> Result<(), String> {
    if !lower_hex(&file.owner, OWNER_HEX_LEN) {
        return Err(format!("owner must be {OWNER_HEX_LEN} lower-case hex characters"));
    }
    if file.guests.len() > MAX_GUESTS {
        return Err(format!("at most {MAX_GUESTS} guests; the list has {}", file.guests.len()));
    }
    for (i, g) in file.guests.iter().enumerate() {
        let n = i + 1;
        if g.kind != VIEW {
            return Err(format!("credential {n}: kind must be \"view\" (this file never holds another kind)"));
        }
        if !name_ok(&g.name) {
            return Err(format!("credential {n}: name must be 1 to 32 characters of [a-z0-9-]"));
        }
        if file.guests[..i].iter().any(|o| o.name == g.name) {
            return Err(format!("credential {n}: the name is already used by another guest"));
        }
        if !lower_hex(&g.secret_sha256, HASH_HEX_LEN) {
            return Err(format!("credential {n}: secret_sha256 must be {HASH_HEX_LEN} lower-case hex characters"));
        }
        let printable = |s: &str| (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic());
        if !printable(&g.created) || !printable(&g.made_by) {
            return Err(format!("credential {n}: created and made_by must be 1 to 40 printable characters"));
        }
    }
    Ok(())
}

/// Parses the text of the file.
pub fn parse(text: &str) -> Result<GuestsFile, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| toml_error(&e))?;
    match table.get("version") {
        None => return Err("version is missing (this linkwatch reads version = 1)".into()),
        Some(toml::Value::Integer(FORMAT_VERSION)) => {}
        Some(toml::Value::Integer(v)) => return Err(format!("version = {v} is not supported (this linkwatch reads version = 1)")),
        Some(_) => return Err("version must be the number 1".into()),
    }
    let raw: FileIn = toml::from_str(text).map_err(|e| toml_error(&e))?;
    let file = GuestsFile { owner: raw.owner, guests: raw.credential };
    validate(&file)?;
    Ok(file)
}

/// A TOML error without the value or the key: an unknown key can be a pasted secret.
fn toml_error(e: &toml::de::Error) -> String {
    let msg = e.message();
    if msg.starts_with("unknown field") {
        "unknown key (this linkwatch reads only version, owner and [[credential]] with name, kind, secret_sha256, created, made_by)".into()
    } else if msg.starts_with("missing field") {
        "a key is missing".into()
    } else if msg.starts_with("duplicate") {
        "duplicate key".into()
    } else {
        "not valid TOML for this file".into()
    }
}

/// Reads the file at `path`.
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
    match parse(&text) {
        Ok(f) => GuestsRead::Good(f),
        Err(m) => GuestsRead::Bad(format!("{}: {m}", path.display())),
    }
}

/// A regular file that no other user can change: another writer could add guests.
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

/// The text of the file.
pub fn render(file: &GuestsFile) -> String {
    let body = toml::to_string(&FileOut { version: FORMAT_VERSION, owner: &file.owner, credential: &file.guests }).unwrap_or_default();
    format!(
        "# linkwatch guest (view-only) credentials, written by the service. Hashes only, no secret.\n\
         # Revoke: sudo linkwatch web revoke <name>    All: sudo linkwatch web revoke --all\n{body}"
    )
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
