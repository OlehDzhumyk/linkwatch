//! A person's mark "bad now" (task 0428, docs/design/canary-mark-and-stats.md §1.1, §1.2): the
//! request that the CLI writes and the web sends, the recorded mark, and the one check of the note
//! and of `ago_s` that the intake and the CLI both call.
//!
//! The note is person text: only the owner role, the CLI of a data-dir reader and the `admin`
//! pack see it. It is never an `EventKind::Note` (that text is read by prefix).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Limits of a mark.
pub mod mark_limits {
    /// The most characters of a note: one sentence; longer is refused, not cut.
    pub const MARK_NOTE_MAX_CHARS: usize = 200;
    /// The most seconds of "it started N s ago", and the age of a request file after which it is
    /// `late`: a person remembers an hour, not a day.
    pub const MARK_MAX_AGO_S: u32 = 3600;
    /// The most bytes of a request file (a note of 200 characters of 4 bytes, and the frame).
    pub const MARK_REQUEST_MAX_BYTES: u64 = 2048;
    /// One mark per this many seconds: a double click is one mark.
    pub const MARK_MIN_GAP_S: i64 = 10;
    /// The request file format.
    pub const MARK_REQUEST_VERSION: u32 = 1;
}
use mark_limits::*;

/// The request file `<data_dir>/marks/in/<random>.json` of the CLI; the web builds the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkRequest {
    pub v: u32,
    pub requested_at: DateTime<Utc>,
    #[serde(default)]
    pub ago_s: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Where a mark came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MarkSource {
    Web,
    Cli,
}

/// A recorded mark: the `mark` event of the events stream (ADR 0018 option a).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct Mark {
    /// `m-<YYYYMMDDTHHMMSSZ>-<4 hex>`.
    pub id: String,
    /// The moment the person means: request time - `ago_s`.
    pub at: DateTime<Utc>,
    pub source: MarkSource,
    /// The checked note; absent for no note, and for every reader that is not the owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Accepted after the service was down (the request was older than `MARK_MAX_AGO_S`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    // Absent in the JSON when false: optional in the binding too (review 0428 r1 f6).
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub late: bool,
}

/// Why a request makes no mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkRefusal {
    /// The note is longer than [`MARK_NOTE_MAX_CHARS`] after the clean-up.
    NoteTooLong,
    /// `ago_s` is more than [`MARK_MAX_AGO_S`].
    AgoTooLarge,
    /// The request file has a newer format.
    NewerVersion,
    /// A mark was accepted less than [`MARK_MIN_GAP_S`] before: its id.
    TooSoon(String),
}

/// The one check of the note and of `ago_s`: trims the note and removes control characters; an
/// empty note is no note. The intake and the CLI call it, so the CLI refuses before it writes.
pub fn check_mark_input(note: Option<&str>, ago_s: u32) -> Result<Option<String>, MarkRefusal> {
    if ago_s > MARK_MAX_AGO_S {
        return Err(MarkRefusal::AgoTooLarge);
    }
    let Some(raw) = note else { return Ok(None) };
    let clean: String = raw.chars().filter(|c| !c.is_control()).collect();
    let clean = clean.trim();
    if clean.chars().count() > MARK_NOTE_MAX_CHARS {
        return Err(MarkRefusal::NoteTooLong);
    }
    Ok((!clean.is_empty()).then(|| clean.to_owned()))
}

/// The id of a mark at `at` with 16 random bits.
pub fn mark_id(at: DateTime<Utc>, random: u16) -> String {
    format!("m-{}-{random:04x}", at.format("%Y%m%dT%H%M%SZ"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn the_note_check_cleans_and_refuses_but_never_cuts() {
        assert_eq!(check_mark_input(Some("  call\u{7} froze\n "), 0), Ok(Some("call froze".into())));
        assert_eq!(check_mark_input(Some(" \t "), 60), Ok(None), "an empty note is no note");
        let long = "ї".repeat(MARK_NOTE_MAX_CHARS);
        assert_eq!(check_mark_input(Some(&long), 0), Ok(Some(long.clone())), "characters, not bytes");
        assert_eq!(check_mark_input(Some(&format!("{long}x")), 0), Err(MarkRefusal::NoteTooLong));
        assert_eq!(check_mark_input(None, MARK_MAX_AGO_S + 1), Err(MarkRefusal::AgoTooLarge));
    }

    /// Review 0428 r1 f6: the JSON leaves `late` out when it is false, so the TypeScript binding
    /// says that the field can be absent.
    #[cfg(feature = "ts")]
    #[test]
    fn late_is_optional_in_the_binding_as_in_the_json() {
        use ts_rs::TS;
        let at = Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 5).unwrap();
        let m = Mark { id: mark_id(at, 1), at, source: MarkSource::Web, note: None, late: false };
        assert!(serde_json::to_value(&m).unwrap().get("late").is_none(), "the JSON has no `late` when false");
        let decl = Mark::decl(&ts_rs::Config::default());
        assert!(decl.contains("late?: boolean"), "{decl}");
    }

    #[test]
    fn a_mark_id_holds_the_second_and_four_hex() {
        let at = Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 5).unwrap();
        assert_eq!(mark_id(at, 0x0a1b), "m-20260301T120005Z-0a1b");
    }
}
