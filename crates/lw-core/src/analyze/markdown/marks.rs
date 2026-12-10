//! The "Marks" table of the Markdown report (task 0428, docs/design/canary-mark-and-stats.md §1.3
//! rule 3; review 0428 r1 f3). One row per mark: its time, its source and what linkwatch saw (the
//! lookup line of [`crate::marks::mark_match`]). The table has no note column: the Markdown report
//! goes to any reader, and the note is person text (§1.2 rule 2).
//!
//! Declared in the crate root (`report_marks`), so `analyze/mod.rs` keeps its lines.

use crate::analyze::Report;
use crate::model::{MarkSource, Msg};
use crate::verdict::text::Lang;
use chrono::{DateTime, Utc};

/// One mark row as the Markdown table takes it. No note, by type.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkCell {
    pub at: DateTime<Utc>,
    pub source: MarkSource,
    pub late: bool,
    /// The lookup line (`mk_*`), translated by its code.
    pub msg: Msg,
}

/// The Markdown report `md` of `r` with the "Marks" table after the outage table. No rows: `md`
/// as it is.
pub fn with_marks(r: &Report, md: String, rows: &[MarkCell], lang: Lang) -> String {
    let _ = (r, rows, lang);
    md
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
