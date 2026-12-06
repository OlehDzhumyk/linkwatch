//! The one rule for reading a stored line (docs/CONTRACTS.md, "Session format").
//!
//! Every line and `meta.json` carry the format version `v` ([`SCHEMA_VERSION`]). A new field is
//! optional or defaulted, so a line of the same version with a field this reader does not know
//! still loads. A line of a newer version is not read: its fields can mean something else, and a
//! wrong reading could blame the network. The reader counts it, and the report names it.
//!
//! The version is read from the light view [`LineHead`] (`v` and `seq` only), so a newer line is
//! [`Unread::Newer`] also when it renamed or removed a field that this version needs. Every reader
//! of stored lines (the full reader, the line count of the cap, the hop seed) applies
//! [`readable`] to it, so they agree on which lines exist.

use crate::model::{Envelope, SCHEMA_VERSION};
use serde::Deserialize;

/// Why a stored line was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// Not JSON, or not an envelope this version knows.
    Malformed,
    /// Written by a newer linkwatch: its `v` is greater than [`SCHEMA_VERSION`].
    Newer,
}

/// The light view of a stored line: the two fields that every version keeps. Parsing it skips
/// the record, so a counting pass costs much less than a full [`Envelope`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct LineHead {
    /// The format version of the line.
    pub v: u32,
    /// The number of the line in its data dir.
    pub seq: u64,
}

/// Whether this version reads a line of format version `v`.
pub fn readable(v: u32) -> bool {
    v <= SCHEMA_VERSION
}

impl LineHead {
    /// Reads the head of one stored line, or why the line is not read.
    pub fn from_line(bytes: &[u8]) -> Result<LineHead, Unread> {
        let head: LineHead = serde_json::from_slice(bytes).map_err(|_| Unread::Malformed)?;
        if readable(head.v) { Ok(head) } else { Err(Unread::Newer) }
    }
}

impl Envelope {
    /// Reads one stored line (without its newline) by the rule of this module.
    ///
    /// The full parse comes first because nearly every line passes it: the head is parsed only
    /// for a line that fails, to tell a newer line from a malformed one.
    pub fn from_line(bytes: &[u8]) -> Result<Envelope, Unread> {
        match serde_json::from_slice::<Envelope>(bytes) {
            Ok(env) if readable(env.v) => Ok(env),
            Ok(_) => Err(Unread::Newer),
            Err(_) => LineHead::from_line(bytes).and(Err(Unread::Malformed)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(v: u32, extra: &str) -> String {
        format!(
            r#"{{"v":{v},"run":"r","seq":1,"ts":"2026-01-15T10:00:00.000Z","mono_ns":0,"type":"event","kind":"note","text":"x"{extra}}}"#
        )
    }

    #[test]
    fn a_line_loads_by_its_version_and_ignores_unknown_fields() {
        assert_eq!(Envelope::from_line(line(SCHEMA_VERSION, "").as_bytes()).map(|e| e.seq), Ok(1));
        // A field that a later version of the same format adds (optional by the rule) loads.
        assert_eq!(Envelope::from_line(line(SCHEMA_VERSION, r#","later_field":7"#).as_bytes()).map(|e| e.seq), Ok(1));
        assert_eq!(Envelope::from_line(line(SCHEMA_VERSION + 1, "").as_bytes()).map(|e| e.seq), Err(Unread::Newer));
        assert_eq!(Envelope::from_line(b"{not json").map(|e| e.seq), Err(Unread::Malformed));
    }

    #[test]
    fn a_newer_line_without_the_fields_of_this_version_is_newer_not_malformed() {
        // Task 0328: a version 2 line that renamed `run`, `ts` and the record fields.
        let renamed = format!(r#"{{"v":{},"seq":5,"time":"2026-01-15T10:00:00.000Z","what":"x"}}"#, SCHEMA_VERSION + 1);
        assert_eq!(Envelope::from_line(renamed.as_bytes()).map(|e| e.seq), Err(Unread::Newer));
        assert_eq!(LineHead::from_line(renamed.as_bytes()), Err(Unread::Newer));
        // The same shape at this version is malformed: a line of this version must be whole.
        let broken = format!(r#"{{"v":{SCHEMA_VERSION},"seq":5,"time":"2026-01-15T10:00:00.000Z"}}"#);
        assert_eq!(Envelope::from_line(broken.as_bytes()).map(|e| e.seq), Err(Unread::Malformed));
        assert_eq!(LineHead::from_line(broken.as_bytes()), Ok(LineHead { v: SCHEMA_VERSION, seq: 5 }));
        // Without `v` or `seq` a line has no head.
        assert_eq!(LineHead::from_line(br#"{"seq":5}"#), Err(Unread::Malformed));
        assert_eq!(LineHead::from_line(br#"{"v":1}"#), Err(Unread::Malformed));
    }
}
