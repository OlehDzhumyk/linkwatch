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

/// The heading of the outage table of `to_markdown`: the "Marks" table comes after its section.
const OUTAGES_HEADING: &str = "\n## Outages (longer than micro-drops)\n";

struct Words {
    heading: &'static str,
    columns: &'static str,
    web: &'static str,
    late: &'static str,
}

fn words(lang: Lang) -> Words {
    match lang {
        Lang::En => Words { heading: "## Marks \"bad now\"", columns: "| time | source | what linkwatch saw |", web: "web", late: "late" },
        Lang::Uk => {
            Words {
                heading: "## Позначки «погано зараз»", columns: "| час | джерело | що бачив linkwatch |", web: "веб", late: "пізня"
            }
        }
    }
}

/// The "Marks" section: the times in the zone of the report, as the outage table.
fn section(r: &Report, rows: &[MarkCell], lang: Lang) -> String {
    use std::fmt::Write;
    let w = words(lang);
    let mut s = format!("\n{}\n\n{}\n|---|---|---|\n", w.heading, w.columns);
    for m in rows {
        let source = match m.source {
            MarkSource::Web => w.web,
            MarkSource::Cli => "CLI",
        };
        let late = if m.late { format!(" ({})", w.late) } else { String::new() };
        let at = m.at.with_timezone(&r.tz()).format("%Y-%m-%d %H:%M:%S");
        let line = crate::marks::code_line(&m.msg, lang);
        // A table cell holds no `|` and no line break (the rule of `analyze::markdown::cell`).
        let line = line.replace('|', "\\|").replace(['\n', '\r'], " ");
        let _ = writeln!(s, "| {at} | {source}{late} | {line} |");
    }
    s
}

/// The Markdown report `md` of `r` with the "Marks" table after the outage table. No rows: `md`
/// as it is.
pub fn with_marks(r: &Report, md: String, rows: &[MarkCell], lang: Lang) -> String {
    if rows.is_empty() {
        return md;
    }
    let after = md.find(OUTAGES_HEADING).map_or(md.len(), |at| {
        let from = at + OUTAGES_HEADING.len();
        md[from..].find("\n## ").map_or(md.len(), |next| from + next)
    });
    let mut out = md;
    out.insert_str(after, &section(r, rows, lang));
    out
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
