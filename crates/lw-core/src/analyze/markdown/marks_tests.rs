//! Review 0428 r1 f3: the Markdown report lists the marks in a table "Marks", EN and UK, with no note.

use super::*;
use crate::analyze::to_markdown;
use chrono::TimeZone;

fn rows() -> Vec<MarkCell> {
    let at = |m| Utc.with_ymd_and_hms(2026, 3, 1, 12, m, 0).unwrap();
    let no_fault = crate::msg!("mk_no_fault", "linkwatch saw no fault at this time.");
    let near = crate::msg!("mk_near_bad", "linkwatch saw a short fault {n} s from this time.", n = 12);
    vec![
        MarkCell { at: at(5), source: MarkSource::Web, late: false, msg: no_fault },
        MarkCell { at: at(9), source: MarkSource::Cli, late: true, msg: near },
    ]
}

/// The lines of the section that starts with `heading`, up to the next section.
fn section<'a>(md: &'a str, heading: &str) -> Vec<&'a str> {
    let from = md.find(heading).unwrap_or_else(|| panic!("no {heading:?} in:\n{md}"));
    md[from..].lines().skip(1).take_while(|l| !l.starts_with("## ")).filter(|l| !l.is_empty()).collect()
}

#[test]
fn the_markdown_report_lists_the_marks_after_the_outages_in_en_and_uk() {
    let r = Report { monitor_gaps: vec!["a gap".into()], ..Default::default() };
    let md = with_marks(&r, to_markdown(&r), &rows(), Lang::En);
    assert_eq!(
        section(&md, "## Marks \"bad now\""),
        [
            "| time | source | what linkwatch saw |",
            "|---|---|---|",
            "| 2026-03-01 12:05:00 | web | linkwatch saw no fault at this time. |",
            "| 2026-03-01 12:09:00 | CLI (late) | linkwatch saw a short fault 12 s from this time. |",
        ]
    );
    let (outages, marks, gaps) = (md.find("## Outages").unwrap(), md.find("## Marks").unwrap(), md.find("## Monitor gaps").unwrap());
    assert!(outages < marks && marks < gaps, "the marks come next to the incidents:\n{md}");

    let uk = with_marks(&r, to_markdown(&r), &rows(), Lang::Uk);
    assert_eq!(
        section(&uk, "## Позначки «погано зараз»"),
        [
            "| час | джерело | що бачив linkwatch |",
            "|---|---|---|",
            "| 2026-03-01 12:05:00 | веб | linkwatch не бачив збою в цей час. |",
            "| 2026-03-01 12:09:00 | CLI (пізня) | linkwatch бачив короткий збій за 12 с від цього часу. |",
        ]
    );
}

#[test]
fn a_report_with_no_mark_has_no_marks_table() {
    let r = Report::default();
    assert_eq!(with_marks(&r, to_markdown(&r), &[], Lang::En), to_markdown(&r));
}
