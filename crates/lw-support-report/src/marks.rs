//! The marks "bad now" in a pack (task 0428, docs/design/canary-mark-and-stats.md §1.2 rule 2).
//! Each mark gives its time and what linkwatch saw (the lookup line). The note is person text:
//! only the `admin` pack holds it; `isp` and `landlord` never do, in any format.

use crate::redact::Redactor;
use crate::session::SessionResult;
use crate::session::evidence::marks::{MarkRow, mark_rows};
use crate::{Audience, SupportLang, SupportPack};
use chrono::{DateTime, Utc};
use lw_core::marks::code_line;
use lw_core::verdict::text::Lang;
use serde::Serialize;
use std::fmt::Write;
use std::path::PathBuf;

/// One mark of a pack.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportMark {
    pub at: DateTime<Utc>,
    /// What linkwatch saw at this time, in the pack language.
    pub line: String,
    /// The note: `admin` only.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub note: Option<String>,
}

struct Words {
    heading: &'static str,
    note: &'static str,
}

fn words(lang: SupportLang) -> Words {
    match lang {
        SupportLang::En => Words { heading: "Marks \"bad now\" (UTC)", note: "note" },
        SupportLang::Uk => Words { heading: "Позначки «погано зараз» (UTC)", note: "примітка" },
    }
}

fn lang(l: SupportLang) -> Lang {
    match l {
        SupportLang::En => Lang::En,
        SupportLang::Uk => Lang::Uk,
    }
}

impl SupportPack {
    /// Puts the marks of the sessions in the pack and renders the ticket text again. The note
    /// stays only in an `admin` pack.
    pub fn add_marks(&mut self, rows: &[MarkRow]) {
        self.put_marks(rows, &[]);
    }

    /// Puts the marks of the sessions in `dirs` (loaded as `views`, same order) in the pack.
    /// `owner`: the reader may read notes (an `Owner` web request, the local CLI); a guest may ask
    /// for `admin`, so its rows lose the note here. The note then reaches only an `admin` pack.
    pub fn add_session_marks(&mut self, dirs: &[PathBuf], views: &[SessionResult], owner: bool) {
        let rows: Vec<MarkRow> =
            dirs.iter().zip(views).flat_map(|(d, v)| mark_rows(d, &v.report)).map(|r| if owner { r } else { r.without_note() }).collect();
        self.put_marks(&rows, views);
    }

    /// The line and the note go through the text rule of the pack, as every other free text of
    /// it (task 0540 f6: a path name made from a MAC, an address in a note).
    pub(crate) fn put_marks(&mut self, rows: &[MarkRow], sessions: &[SessionResult]) {
        let redactor = Redactor::new(self.redaction, sessions);
        let admin = self.audience == Audience::Admin;
        let marks: Vec<SupportMark> = rows
            .iter()
            .map(|r| SupportMark {
                at: r.at,
                line: redactor.text(&code_line(&r.msg, lang(self.lang))),
                note: r.note.as_deref().filter(|_| admin).map(|n| redactor.free_text(n)),
            })
            .collect();
        self.marks = (!marks.is_empty()).then_some(marks);
        self.short_text = crate::render::render_short_text(self);
    }
}

fn stamp(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M:%S").to_string()
}

/// One line of a mark; the note after it (in an `admin` pack only, [`SupportPack::add_marks`]).
fn one(m: &SupportMark, w: &Words) -> String {
    match &m.note {
        Some(n) => format!("{}: {} ({}: {n})", stamp(m.at), m.line, w.note),
        None => format!("{}: {}", stamp(m.at), m.line),
    }
}

/// The ticket text part.
pub(crate) fn short(pack: &SupportPack) -> String {
    let Some(marks) = &pack.marks else { return String::new() };
    let w = words(pack.lang);
    let mut s = format!("\n{}:\n", w.heading);
    for m in marks.iter().take(3) {
        let _ = writeln!(s, "- {}", one(m, &w));
    }
    s
}

pub(crate) fn markdown(s: &mut String, pack: &SupportPack) {
    let Some(marks) = &pack.marks else { return };
    let w = words(pack.lang);
    let _ = writeln!(s, "\n## {}\n", w.heading);
    for m in marks {
        let _ = writeln!(s, "- {}", crate::render::md_cell(&one(m, &w)));
    }
}

pub(crate) fn html(s: &mut String, pack: &SupportPack) {
    let Some(marks) = &pack.marks else { return };
    let w = words(pack.lang);
    let _ = writeln!(s, "<h2>{}</h2><ul>", crate::render::html_esc(w.heading));
    for m in marks {
        let _ = writeln!(s, "<li>{}</li>", crate::render::html_esc(&one(m, &w)));
    }
    s.push_str("</ul>\n");
}
