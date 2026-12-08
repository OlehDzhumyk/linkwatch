//! The web token file (task 0440, docs/design/web-token.md §3): format v1, the reader, the
//! generator and the atomic writer. No error message holds a secret: the reader names keys and
//! lines, never values, and [`Secret`] hides its text in `Debug`.

use serde::{Deserialize, Serialize};
use std::io::{Read as _, Write as _};
use std::path::Path;

/// The token file of a packaged install. It is not a conffile: dpkg never replaces it.
pub const CREDENTIALS_PATH: &str = "/etc/linkwatch/web-credentials.toml";

/// The only format this version reads. A later writer that adds a field which removes access
/// (for example `revoked`) writes a higher version, so this reader refuses it, never ignores it.
pub const FORMAT_VERSION: i64 = 1;

/// The file mode the writer sets, and the most a reader accepts: other users may not read it.
pub const FILE_MODE: u32 = 0o640;

/// Length of a generated secret: 26 base32 characters hold 130 random bits.
const SECRET_LEN: usize = 26;

/// Lowercase base32 without `0 1 8 9`: easy to type on a phone, and it passes the `web.token` rule.
const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Largest file the reader reads. A v1 file is about 300 bytes; the limit keeps a wrong path
/// (for example a large log) from filling the memory of the service.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Starts the repair command at the end of a [`FileToken::Bad`] reason. Only the mode and owner
/// refusals have one. Write and read it only in this file ([`split_fix`]).
const FIX_MARK: &str = "; fix: ";

/// A token. `Debug` never shows it; read it with [`Secret::expose`] only where it is compared or
/// written.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(s: String) -> Self {
        Self(s)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// What the token file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileToken {
    /// No file: the token, if any, comes from the config.
    Missing,
    Good(Secret),
    /// The file exists but gives no token. The text says why and never holds a secret.
    Bad(String),
    /// The file exists but this user may not read it (run as root or the linkwatch group).
    NoAccess(String),
}

/// A [`FileToken::Bad`] reason as (cause, repair command). With a command, the file needs that
/// repair and not a new token.
pub fn split_fix(reason: &str) -> (&str, Option<&str>) {
    reason.rsplit_once(FIX_MARK).map_or((reason, None), |(cause, fix)| (cause, Some(fix)))
}

/// The token rule of `web.token`, also for the file secret.
pub fn token_rule_ok(t: &str) -> bool {
    t.len() >= 16 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileV1 {
    /// Checked from the raw table before the struct is read.
    #[serde(rename = "version")]
    _version: toml::Value,
    #[serde(default)]
    credential: Vec<Credential>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential {
    name: String,
    kind: String,
    secret: String,
    created: String,
}

#[derive(Serialize)]
struct FileOut<'a> {
    version: i64,
    credential: [&'a Credential; 1],
}

/// Reads the token file at `path`.
pub fn read(path: &Path) -> FileToken {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return FileToken::Missing,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return FileToken::NoAccess(format!("cannot read {}: permission denied", path.display()));
        }
        Err(e) => return FileToken::Bad(format!("cannot read {}: {e}", path.display())),
    };
    if let Err(m) = check_file(&file, path) {
        return FileToken::Bad(m);
    }
    let mut text = String::new();
    if let Err(e) = file.take(MAX_FILE_BYTES + 1).read_to_string(&mut text) {
        return FileToken::Bad(format!("cannot read {}: {e}", path.display()));
    }
    if text.len() as u64 > MAX_FILE_BYTES {
        return FileToken::Bad(format!("{} is larger than {MAX_FILE_BYTES} bytes", path.display()));
    }
    match parse(&text) {
        Ok(s) => FileToken::Good(s),
        Err(m) => FileToken::Bad(format!("{}: {m}", path.display())),
    }
}

/// A regular file that other users cannot read and only root owns (checked on the open file, not
/// on the path).
fn check_file(file: &std::fs::File, path: &Path) -> Result<(), String> {
    let meta = file.metadata().map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode() & 0o777;
        if mode & !FILE_MODE != 0 {
            return Err(format!(
                "{} has mode {mode:04o}: other users can read or change the token{FIX_MARK}sudo chmod 0640 {}",
                path.display(),
                path.display()
            ));
        }
        use std::os::unix::fs::MetadataExt;
        if meta.uid() != 0 && !test_owner::trusted(meta.uid(), path) {
            return Err(format!(
                "{} is owned by user id {}, not root: that user can change the token{FIX_MARK}sudo chown root:linkwatch {}",
                path.display(),
                meta.uid(),
                path.display()
            ));
        }
    }
    Ok(())
}

/// The test switch of the owner rule (review 0440 r2 f7): tests run as a normal user, so their
/// files are not owned by root. A test names its temporary directory with [`trust_test_dir`];
/// only files directly in it, owned by the owner of that directory, pass. The switch exists only
/// in builds with debug assertions (tests); a release build never trusts a non-root owner, and
/// no config or environment value reaches it.
#[cfg(unix)]
mod test_owner {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    static DIRS: Mutex<Vec<(u32, PathBuf)>> = Mutex::new(Vec::new());

    pub(super) fn add(uid: u32, dir: &Path) {
        if cfg!(debug_assertions) {
            DIRS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((uid, dir.to_path_buf()));
        }
    }

    pub(super) fn trusted(uid: u32, path: &Path) -> bool {
        cfg!(debug_assertions)
            && path.parent().is_some_and(|dir| {
                DIRS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|(u, d)| *u == uid && d == dir)
            })
    }
}

/// Tests only: token files directly in `dir` that its owner owns pass the owner rule. A no-op in
/// a release build (see `test_owner`).
#[doc(hidden)]
pub fn trust_test_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(meta) = std::fs::metadata(dir) {
        test_owner::add(std::os::unix::fs::MetadataExt::uid(&meta), dir);
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Parses a v1 file and gives the owner secret (docs/design/web-token.md §3).
pub fn parse(text: &str) -> Result<Secret, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| toml_error(text, &e))?;
    match table.get("version") {
        None => return Err("version is missing (this linkwatch reads version = 1)".into()),
        Some(toml::Value::Integer(FORMAT_VERSION)) => {}
        Some(toml::Value::Integer(v)) => {
            return Err(format!("version = {v} is not supported (this linkwatch reads version = 1; a newer linkwatch wrote it)"));
        }
        Some(_) => return Err("version must be the number 1".into()),
    }
    let file: FileV1 = toml::from_str(text).map_err(|e| toml_error(text, &e))?;
    let [c] = <[Credential; 1]>::try_from(file.credential)
        .map_err(|v| format!("[[credential]]: this linkwatch reads exactly one, the file has {}", v.len()))?;
    check_credential(&c)?;
    Ok(Secret(c.secret))
}

fn check_credential(c: &Credential) -> Result<(), String> {
    let name_ok = (1..=32).contains(&c.name.len()) && c.name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !name_ok {
        return Err("credential.name must be 1 to 32 characters of [a-z0-9-]".into());
    }
    if c.kind != "owner" {
        return Err("credential.kind must be \"owner\" (the only kind of this linkwatch)".into());
    }
    if !token_rule_ok(&c.secret) {
        return Err("credential.secret must be at least 16 characters of [A-Za-z0-9_-]".into());
    }
    if !rfc3339_utc(&c.created) {
        return Err("credential.created must be an RFC 3339 UTC time, for example 2026-12-08T10:00:00Z".into());
    }
    Ok(())
}

/// `YYYY-MM-DDTHH:MM:SS[.fff]Z` with values in range.
fn rfc3339_utc(s: &str) -> bool {
    let b = s.as_bytes();
    let num = |r: std::ops::Range<usize>| s.get(r).filter(|p| p.bytes().all(|c| c.is_ascii_digit())).and_then(|p| p.parse::<u32>().ok());
    let seps = b.len() >= 20 && b[4] == b'-' && b[7] == b'-' && b[10] == b'T' && b[13] == b':' && b[16] == b':';
    let tail = s.get(19..).is_some_and(|t| {
        t == "Z"
            || t.strip_prefix('.').and_then(|f| f.strip_suffix('Z')).is_some_and(|f| !f.is_empty() && f.bytes().all(|c| c.is_ascii_digit()))
    });
    let ranges = [(5..7, 1, 12), (8..10, 1, 31), (11..13, 0, 23), (14..16, 0, 59), (17..19, 0, 60)];
    seps && tail && num(0..4).is_some() && ranges.into_iter().all(|(r, lo, hi)| num(r).is_some_and(|v| (lo..=hi).contains(&v)))
}

/// The keys of a v1 file. An error names only these: any other text before `=` can be a secret
/// that was pasted in the wrong place.
const KNOWN_KEYS: [&str; 5] = ["version", "name", "kind", "secret", "created"];

/// A TOML error without the value: the line, a known key on it, and a fixed text. The message of
/// the parser is never shown: `unknown field` echoes the key, other messages can quote a value.
fn toml_error(text: &str, e: &toml::de::Error) -> String {
    let msg = e.message();
    let msg = if msg.starts_with("unknown field") {
        "unknown key (this linkwatch reads only version, name, kind, secret, created)"
    } else if msg.starts_with("missing field") {
        "a key is missing (version = 1 and one [[credential]] with name, kind, secret, created)"
    } else if msg.starts_with("duplicate key") || msg.starts_with("duplicate field") {
        "duplicate key"
    } else {
        "invalid value"
    };
    let Some(start) = e.span().map(|s| s.start) else { return msg.to_string() };
    let line_no = text.get(..start).map_or(0, |t| t.matches('\n').count()) + 1;
    let key = text.lines().nth(line_no - 1).and_then(|l| l.split_once('=')).map(|(k, _)| k.trim()).filter(|k| KNOWN_KEYS.contains(k));
    match key {
        Some(k) => format!("line {line_no}, key {k}: {msg}"),
        None => format!("line {line_no}: {msg}"),
    }
}

/// A new random secret from the OS random source.
pub fn generate() -> anyhow::Result<Secret> {
    let mut bytes = [0u8; SECRET_LEN];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no random bytes from the OS: {e}"))?;
    // 5 bits of each byte: 32 is a divisor of 256, so every character has the same chance.
    Ok(Secret(bytes.iter().map(|b| char::from(ALPHABET[usize::from(b & 31)])).collect()))
}

/// The text of a v1 file with one owner credential.
pub fn render(secret: &Secret, created: &str) -> String {
    let c = Credential { name: "owner".into(), kind: "owner".into(), secret: secret.0.clone(), created: created.into() };
    let body = toml::to_string(&FileOut { version: FORMAT_VERSION, credential: [&c] }).unwrap_or_default();
    format!(
        "# linkwatch web credentials. Secret: do not share or commit this file.\n\
         # Show: sudo linkwatch web token    Replace: sudo linkwatch web token --new\n{body}"
    )
}

/// Writes `text` to `path` in one step: a temporary file in the same directory with mode
/// [`FILE_MODE`] and the group `group` (set before the secret is written), `fsync`, `rename`, then
/// `fsync` of the directory. A crash leaves the old file whole, and at most the temporary file
/// (mode 0640 or narrower), which the next write removes. The error keeps its kind (for example
/// `PermissionDenied`) and never holds the text.
pub fn write_atomic(path: &Path, text: &str, group: Option<u32>) -> std::io::Result<()> {
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().ok_or_else(|| std::io::Error::other(format!("{} has no file name", path.display())))?;
    let tmp = dir.join(format!(".{}.new", name.to_string_lossy()));
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, FILE_MODE);
    let result = (|| {
        let mut f = opts.open(&tmp)?;
        // The mode of `open` is reduced by the umask; the file gets exactly FILE_MODE.
        #[cfg(unix)]
        f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(FILE_MODE))?;
        #[cfg(unix)]
        if let Some(g) = group {
            std::os::unix::fs::fchown(&f, None, Some(g))?;
        }
        #[cfg(not(unix))]
        let _ = group;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result?;
    // The rename is durable only when the directory is on disk too.
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}
