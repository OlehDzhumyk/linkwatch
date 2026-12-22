//! The one rule for reading a stored line (docs/CONTRACTS.md, "Session format").
//!
//! Every line and `meta.json` carry the format version `v` ([`SCHEMA_VERSION`]). A new field is
//! optional or defaulted, so a line of the same version with a field this reader does not know
//! still loads. A line of a newer version is not read: its fields can mean something else, and a
//! wrong reading could blame the network. The reader counts it, and the report names it.
//!
//! A line is [`Unread::Newer`] when its `v` is not [`readable`], also when it renamed or removed
//! a field that this version needs: the light view [`LineHead`] (`v` and `seq` only) gives the
//! version when the full parse fails. Every reader of stored lines applies [`readable`] (the full
//! reader and the live tail through [`Envelope::from_line`]; the line count of the cap and the hop
//! seed to the `v` of their light views), so they agree on which lines exist.

use crate::model::{Envelope, SCHEMA_VERSION};
use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, Visitor};
use std::fmt;

/// Why a stored line was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// Not JSON, or not an envelope this version knows.
    Malformed,
    /// Written by a newer linkwatch: its `v` is greater than [`SCHEMA_VERSION`].
    Newer,
}

/// The light view of a stored line: the two fields that every version keeps. Parsing it skips
/// the record, so a counting pass costs much less than a full [`Envelope`]. Only a JSON object
/// has a head, as only an object is an envelope (a derived parser also takes `[v, seq]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineHead {
    /// The format version of the line.
    pub v: u32,
    /// The number of the line in its data dir.
    pub seq: u64,
}

impl<'de> Deserialize<'de> for LineHead {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_map(HeadVisitor)
    }
}

struct HeadVisitor;

/// A key of a stored line, read without a copy of the key.
#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "lowercase")]
enum Field {
    V,
    Seq,
    #[serde(other)]
    Other,
}

impl<'de> Visitor<'de> for HeadVisitor {
    type Value = LineHead;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a stored line with `v` and `seq`")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<LineHead, A::Error> {
        let (mut v, mut seq) = (None, None);
        while let Some(key) = map.next_key::<Field>()? {
            match key {
                Field::V if v.is_some() => return Err(de::Error::duplicate_field("v")),
                Field::Seq if seq.is_some() => return Err(de::Error::duplicate_field("seq")),
                Field::V => v = Some(map.next_value()?),
                Field::Seq => seq = Some(map.next_value()?),
                Field::Other => {
                    map.next_value::<de::IgnoredAny>()?;
                }
            }
        }
        Ok(LineHead { v: v.ok_or_else(|| de::Error::missing_field("v"))?, seq: seq.ok_or_else(|| de::Error::missing_field("seq"))? })
    }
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
        // Without `v` or `seq`, or when it is not an object, a line has no head.
        assert_eq!(LineHead::from_line(br#"{"seq":5}"#), Err(Unread::Malformed));
        assert_eq!(LineHead::from_line(br#"{"v":1}"#), Err(Unread::Malformed));
        assert_eq!(LineHead::from_line(b"[1,2]"), Err(Unread::Malformed));
        // A repeated key: the head and the full parse agree, so the count and the reader agree.
        let twice = line(SCHEMA_VERSION, r#","seq":2"#);
        assert_eq!(LineHead::from_line(twice.as_bytes()).is_ok(), Envelope::from_line(twice.as_bytes()).is_ok());
    }

    /// Task 0628: `null` in `link`, `rx_delta` or `tx_delta` is "not read". An old line keeps its values,
    /// and a line without one of the keys is damaged, not "not read".
    #[test]
    fn null_is_not_read_and_a_missing_key_is_a_damaged_sample() {
        let sample = |facts: &str| {
            let rec = format!(
                r#""type":"sample","iface":"wlo1","role":"wifi","net":{{"ok":3,"of":3}},"state":"ok","speedtest_active":false{facts}}}"#
            );
            let env = format!(r#"{{"v":{SCHEMA_VERSION},"run":"r","seq":1,"ts":"2026-01-15T10:00:00.000Z","mono_ns":0,{rec}"#);
            Envelope::from_line(env.as_bytes()).map(|e| match e.rec {
                crate::model::Record::Sample(s) => (s.link.map(|l| l.carrier), s.rx_delta, s.tx_delta),
                other => panic!("{other:?}"),
            })
        };
        let link = r#""link":{"present":true,"up":true,"carrier":true,"rx_bytes":0,"tx_bytes":0}"#;
        assert_eq!(sample(&format!(r#",{link},"rx_delta":7,"tx_delta":0"#)), Ok((Some(true), Some(7), Some(0))));
        assert_eq!(sample(r#","link":null,"rx_delta":null,"tx_delta":null"#), Ok((None, None, None)));
        for facts in [r#","rx_delta":7,"tx_delta":0"#.to_string(), format!(r#",{link},"tx_delta":0"#), format!(r#",{link},"rx_delta":7"#)] {
            assert_eq!(sample(&facts), Err(Unread::Malformed), "{facts}");
        }
    }
}
