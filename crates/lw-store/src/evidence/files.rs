//! The read side of `<session>/evidence/` for the one loader (`lw-session`, ADR 0018 D6). It reads
//! files and writes only the `read/<key>` mark; it judges nothing.

use super::{READ_DIR, index};
use crate::model::{EvidenceBundle, EvidenceIndex, EvidenceRead, evidence_read};
use std::io::{self, Read};
use std::path::Path;

/// The most bytes of one unpacked bundle that a reader takes: well over the 64 KiB target, so a
/// file over it is broken, not big.
const BUNDLE_READ_MAX: u64 = 64 * 1024 * 1024;

/// A key as the store writes it: `<kind>-<time>` and an optional `-n`; letters, digits and `-`
/// only, so a key from a request never names another file.
pub fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 64 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The index of a session. A missing file is an empty index.
pub fn read_index(session_dir: &Path) -> io::Result<EvidenceRead<EvidenceIndex>> {
    match std::fs::read(index::dir_of(session_dir).join(index::INDEX_FILE)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(EvidenceRead::Read(EvidenceIndex::default())),
        Err(e) => Err(e),
        Ok(bytes) => Ok(evidence_read(&bytes)),
    }
}

/// The bundle `<key>.json.gz`; `None` when the key is not valid or the file is not there.
pub fn read_bundle(session_dir: &Path, key: &str) -> io::Result<Option<EvidenceRead<EvidenceBundle>>> {
    if !valid_key(key) {
        return Ok(None);
    }
    let f = match std::fs::File::open(index::dir_of(session_dir).join(format!("{key}.json.gz"))) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        r => r?,
    };
    let mut bytes = Vec::new();
    if flate2::read::GzDecoder::new(f).take(BUNDLE_READ_MAX).read_to_end(&mut bytes).is_err() {
        return Ok(Some(EvidenceRead::Malformed));
    }
    Ok(Some(evidence_read(&bytes)))
}

/// A person read the bundle `key` (the `read/<key>` mark is there).
pub fn is_read(session_dir: &Path, key: &str) -> bool {
    valid_key(key) && index::dir_of(session_dir).join(READ_DIR).join(key).exists()
}

/// Writes the `read/<key>` mark (ADR 0018 D6 rule 2: only a reader with data-dir rights calls it).
pub fn mark_read(session_dir: &Path, key: &str) -> io::Result<()> {
    if !valid_key(key) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a bundle key"));
    }
    super::make_dirs(session_dir)?;
    crate::write_atomic(&index::dir_of(session_dir).join(READ_DIR).join(key), b"")
}
