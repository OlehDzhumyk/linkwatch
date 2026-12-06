//! The one rule for reading a stored line (docs/CONTRACTS.md, "Session format").
//!
//! Every line and `meta.json` carry the format version `v` ([`SCHEMA_VERSION`]). A new field is
//! optional or defaulted, so a line of the same version with a field this reader does not know
//! still loads. A line of a newer version is not read: its fields can mean something else, and a
//! wrong reading could blame the network. The reader counts it, and the report names it.

use crate::model::{Envelope, SCHEMA_VERSION};

/// Why a stored line was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// Not JSON, or not an envelope this version knows.
    Malformed,
    /// Written by a newer linkwatch: its `v` is greater than [`SCHEMA_VERSION`].
    Newer,
}

impl Envelope {
    /// Reads one stored line (without its newline) by the rule of this module.
    pub fn from_line(bytes: &[u8]) -> Result<Envelope, Unread> {
        let env: Envelope = serde_json::from_slice(bytes).map_err(|_| Unread::Malformed)?;
        if env.v > SCHEMA_VERSION {
            return Err(Unread::Newer);
        }
        Ok(env)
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
}
