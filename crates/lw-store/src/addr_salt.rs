//! The salt of the public address hash of a session (task 0225): the file `<session>/addr_salt`,
//! 128 random bits as 32 hex digits, mode 0600 on Unix.
//!
//! It is not in `meta.json`: whoever holds the salt can test every IPv4 address against a hash, so
//! it never leaves the host (no API answer, support pack or evidence bundle reads this file). A
//! restarted run of the same session reads the same salt, so its hashes compare with the ones
//! before.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

pub const ADDR_SALT_FILE: &str = "addr_salt";
const SALT_LEN: usize = 16;

/// The salt of the session in `dir`; makes it on the first call. A file that does not hold a salt
/// is an error and is kept as it is: a new salt would break the comparison with the hashes before.
pub fn load_or_create(dir: &Path) -> io::Result<[u8; SALT_LEN]> {
    let path = dir.join(ADDR_SALT_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => return parse(&text),
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        Err(_) => {}
    }
    let salt = random()?;
    let tmp = dir.join(tmp_name()?);
    // A link never replaces a file: when another run made the salt first, its salt wins.
    let linked = write_new(&tmp, &salt).and_then(|()| fs::hard_link(&tmp, &path));
    let _ = fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(salt),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => parse(&fs::read_to_string(&path)?),
        Err(e) => Err(e),
    }
}

/// A name of its own for each call: a file that a crash left cannot block a later call, and two
/// calls never write one file. The next open of the session removes a leftover (`*.tmp`, `recover`).
fn tmp_name() -> io::Result<String> {
    Ok(format!(".addr_salt.{}.tmp", hex(&random()?)))
}

/// `create_new`: never writes into a file or through a link that is already there, so the mode is
/// always the one of [`owner_only`].
fn write_new(tmp: &Path, salt: &[u8; SALT_LEN]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    owner_only(&mut options);
    let mut f = options.open(tmp)?;
    f.write_all(hex(salt).as_bytes())?;
    f.sync_all()
}

#[cfg(unix)]
fn owner_only(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
}

/// No file mode: the file gets the default rights of the directory.
#[cfg(not(unix))]
fn owner_only(_: &mut OpenOptions) {}

fn random() -> io::Result<[u8; SALT_LEN]> {
    let mut salt = [0u8; SALT_LEN];
    getrandom::fill(&mut salt).map_err(|e| io::Error::other(format!("no random bytes from the OS: {e}")))?;
    Ok(salt)
}

fn hex(salt: &[u8; SALT_LEN]) -> String {
    salt.iter().map(|b| format!("{b:02x}")).collect()
}

/// The error text never holds the file content.
fn parse(text: &str) -> io::Result<[u8; SALT_LEN]> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "the addr_salt file holds no salt");
    let text = text.trim();
    if text.len() != SALT_LEN * 2 {
        return Err(bad());
    }
    let mut salt = [0u8; SALT_LEN];
    for (i, b) in salt.iter_mut().enumerate() {
        *b = text.get(i * 2..i * 2 + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or_else(bad)?;
    }
    Ok(salt)
}

#[cfg(test)]
#[path = "addr_salt_tests.rs"]
mod tests;
