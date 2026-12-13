//! Renderers for [`SupportPack`]: Layer 1 plain ticket text (`<= 2000` chars),
//! Layer 2 structured Markdown, and self-contained offline printable HTML (`@media print`).

use super::{SupportLang, SupportPack, i18n};
use lw_core::pack_rules::RowOrder;
use lw_core::verdict::printed_point_dbm;
use std::fmt::Write;

mod evidence; // task 0427 part b
mod tables;
use tables::{html_incidents, html_points, md_incidents, md_points};

const SHORT_TEXT_LIMIT: usize = 2000;
/// The ticket text lists at most this many incidents.
const SHORT_TEXT_ROWS: usize = 5;

/// The cause cell of an incident row. An inconclusive row says so, and keeps the layer it would
/// blame in brackets, so nobody reads it as a confirmed fault of that layer.
fn cause_label(inc: &super::SupportIncidentRow, lang: SupportLang) -> String {
    let cause = i18n::cause_name(lang, &inc.cause);
    if inc.inconclusive { format!("{} ({cause})", i18n::sec_headings(lang).not_attributed) } else { cause.to_string() }
}

/// Layer 1 copy-paste ticket summary guaranteed `<= 2000` Unicode scalar characters.
pub fn render_short_text(pack: &SupportPack) -> String {
    let h = i18n::sec_headings(pack.lang);
    let mut s = String::new();
    let _ = writeln!(s, "{}", pack.title);
    let _ = writeln!(
        s,
        "{}: {} ({})",
        h.readiness,
        i18n::readiness_label(pack.lang, pack.readiness.level),
        i18n::audience_label(pack.lang, pack.audience)
    );
    let _ = writeln!(s, "\n{}", pack.verdict_headline);

    if !pack.readiness.warnings.is_empty() {
        for w in &pack.readiness.warnings {
            let _ = writeln!(s, "! {w}");
        }
    }

    if !pack.session_limits.is_empty() {
        let _ = writeln!(s, "\n{}:", h.limits);
        for l in &pack.session_limits {
            let _ = writeln!(s, "! {l}");
        }
    }

    if !pack.ruled_out.items.is_empty() {
        let _ = writeln!(s, "\n{}:", h.ruled_out);
        for r in pack.ruled_out.items.iter().take(6) {
            let _ = writeln!(s, "[x] {r}");
        }
    }

    if !pack.asks.is_empty() {
        let _ = writeln!(s, "\n{}:", h.asks);
        for (i, a) in pack.asks.iter().take(3).enumerate() {
            let _ = writeln!(s, "{}. {}", i + 1, a.summary);
        }
    }

    // Review 0427b r1 f2, 0428 r1 f4: the evidence and marks parts keep their room; the incident
    // rows take what is left.
    let evidence = evidence::short(pack);
    let marks = crate::marks::short(pack); // task 0428
    if !pack.incidents.is_empty() {
        let section = short_incidents(pack, &s, evidence.chars().count() + marks.chars().count());
        s.push_str(&section);
    } else if !pack.points.is_empty() {
        let _ = writeln!(s, "\n{}:", h.points);
        for p in pack.points.iter().take(6) {
            let sig = p.signal_med.map_or_else(String::new, |v| format!(", {} dBm", printed_point_dbm(v)));
            let cov = p.coverage.map_or_else(String::new, |c| format!(", {}", i18n::measured_of_time(pack.lang, c.measured_pct())));
            let _ = match p.availability_pct {
                Some(pct) => writeln!(s, "- {}: {pct:.2}% ({}{sig}{cov})", p.label, p.status),
                None => writeln!(s, "- {}: {}", p.label, p.status),
            };
        }
    }

    s.push_str(&evidence);
    s.push_str(&marks);

    if let Some(m) = pack.methodology.first() {
        let _ = write!(s, "\n{m}");
    }

    truncate_chars(s.trim(), SHORT_TEXT_LIMIT)
}

/// The incident section of the ticket text. It lists as many rows as fit after `before` and
/// before the `reserved` characters of the evidence and marks parts, so the cut at
/// `SHORT_TEXT_LIMIT` never makes the "N of M shown" line false and never cuts these parts.
fn short_incidents(pack: &SupportPack, before: &str, reserved: usize) -> String {
    let h = i18n::sec_headings(pack.lang);
    let order = RowOrder::of(pack.audience);
    let section = |n: usize| {
        let rows = order.keep(&pack.incidents, n, |r| (r.inconclusive, r.duration_s));
        let note = i18n::incidents_shown(pack.lang, order, rows.len(), pack.incidents_total);
        let mut s = format!("\n{}:\n{note}\n", h.incidents);
        for inc in rows {
            let cause = cause_label(inc, pack.lang);
            let sec = i18n::units(pack.lang).second;
            let _ = writeln!(s, "- {} ({}) · {} {:.0}{sec} [{cause}]", inc.start_utc, inc.start_local, inc.iface, inc.duration_s);
        }
        s
    };
    let room = SHORT_TEXT_LIMIT.saturating_sub(before.chars().count() + reserved);
    let most = pack.incidents.len().min(SHORT_TEXT_ROWS);
    (1..=most).rev().map(&section).find(|s| s.chars().count() <= room).unwrap_or_else(|| section(0))
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut out: String = text.chars().take(keep).collect();
    // Avoid breaking inside the last word if a whitespace boundary sits close by.
    if let Some(ws) = out.rfind(|c: char| c.is_whitespace())
        && ws > keep.saturating_sub(48)
    {
        out.truncate(ws);
    }
    out.push('…');
    out
}

/// Layer 2 Markdown attachment with UTC+local incident table and Markdown table escaping.
pub fn render_markdown(pack: &SupportPack) -> String {
    let h = i18n::sec_headings(pack.lang);
    let mut s = String::new();
    let _ = writeln!(s, "# {}\n", pack.title);
    let _ = writeln!(
        s,
        "**{}:** {} · **{}:** {}\n",
        h.audience,
        i18n::audience_label(pack.lang, pack.audience),
        h.readiness,
        i18n::readiness_label(pack.lang, pack.readiness.level)
    );
    let _ = writeln!(s, "{}\n", pack.verdict_headline);

    if !pack.readiness.warnings.is_empty() {
        for w in &pack.readiness.warnings {
            let _ = writeln!(s, "> **{}:** {w}", h.note);
        }
        s.push('\n');
    }

    if !pack.session_limits.is_empty() {
        md_list(&mut s, h.limits, &pack.session_limits);
        s.push('\n');
    }

    let _ = writeln!(s, "## {}\n", h.method);
    for m in &pack.methodology {
        let _ = writeln!(s, "- {m}");
    }

    if !pack.ruled_out.items.is_empty() {
        let _ = writeln!(s, "\n## {}\n", h.ruled_out);
        for item in &pack.ruled_out.items {
            let _ = writeln!(s, "- [x] {item}");
        }
    }

    if !pack.asks.is_empty() {
        let _ = writeln!(s, "\n## {}\n", h.asks);
        for a in &pack.asks {
            let _ = writeln!(s, "- **{}** — {}", a.summary, a.rationale);
            if !a.evidence_timestamps.is_empty() {
                let _ = writeln!(s, "  - {}: {}", h.timestamps, a.evidence_timestamps.join(", "));
            }
        }
    }

    if !pack.findings.is_empty() {
        let _ = writeln!(s, "\n## {}\n", h.findings);
        for f in &pack.findings {
            let _ = writeln!(s, "- {f}");
        }
    }

    if !pack.points.is_empty() {
        md_points(&mut s, pack);
    }

    md_incidents(&mut s, pack);
    evidence::markdown(&mut s, pack);
    crate::marks::markdown(&mut s, pack); // task 0428

    if !pack.security_notes.is_empty() {
        let _ = writeln!(s);
        md_list(&mut s, h.security, &pack.security_notes);
    }

    if !pack.free_text_notes.is_empty() {
        let _ = writeln!(s);
        md_list(&mut s, h.free_notes, &pack.free_text_notes);
    }
    s
}

fn md_list(s: &mut String, heading: &str, items: &[String]) {
    let _ = writeln!(s, "## {heading}\n");
    for item in items {
        let _ = writeln!(s, "- {item}");
    }
}

fn html_list(s: &mut String, heading: &str, items: &[String]) {
    if items.is_empty() {
        return;
    }
    let _ = writeln!(s, "<h2>{}</h2><ul>", html_esc(heading));
    for item in items {
        let _ = writeln!(s, "<li>{}</li>", html_esc(item));
    }
    s.push_str("</ul>\n");
}

/// Self-contained printable HTML document with `@media print`, strict HTML escaping,
/// zero external assets, and zero JavaScript. Intended for attachment downloads.
pub fn render_html(pack: &SupportPack) -> String {
    let h = i18n::sec_headings(pack.lang);
    let lang_code = match pack.lang {
        SupportLang::En => "en",
        SupportLang::Uk => "uk",
    };
    let mut s = String::new();
    let _ = writeln!(s, "<!doctype html>\n<html lang=\"{lang_code}\">\n<head>\n<meta charset=\"utf-8\">");
    let _ = writeln!(s, "<title>{}</title>", html_esc(&pack.title));
    let _ = writeln!(
        s,
        "<style>
:root {{ --fg:#181b20; --muted:#566070; --bg:#ffffff; --card:#f6f8fa; --border:#d8dee6; --ok:#166534; --warn:#b45309; --bad:#b91c1c; }}
body {{ font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif; color: var(--fg); background: var(--bg); margin: 28px auto; max-width: 920px; padding: 0 20px; line-height: 1.48; font-size: 14px; }}
h1 {{ font-size: 20px; margin: 0 0 6px; }}
h2 {{ font-size: 15px; margin: 20px 0 8px; border-bottom: 1px solid var(--border); padding-bottom: 4px; }}
.meta {{ color: var(--muted); font-size: 13px; margin-bottom: 14px; }}
.lead {{ background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 12px 14px; font-weight: 600; }}
.warn {{ background: #fffbeb; border: 1px solid #f59e0b; border-radius: 6px; padding: 9px 12px; margin: 8px 0; font-size: 13px; }}
ul {{ margin: 6px 0; padding-left: 20px; }}
li {{ margin: 4px 0; }}
table {{ width: 100%; border-collapse: collapse; margin: 8px 0; font-size: 12.5px; }}
th, td {{ border: 1px solid var(--border); padding: 6px 8px; text-align: left; vertical-align: top; }}
th {{ background: var(--card); font-weight: 600; }}
.mono {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; }}
@media print {{ body {{ margin: 0; max-width: none; padding: 0; }} .lead, th {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; }} }}
</style>\n</head>\n<body>"
    );

    let _ = writeln!(s, "<h1>{}</h1>", html_esc(&pack.title));
    let _ = writeln!(
        s,
        "<p class=\"meta\"><strong>{}:</strong> {} &middot; <strong>{}:</strong> {}</p>",
        html_esc(h.audience),
        html_esc(i18n::audience_label(pack.lang, pack.audience)),
        html_esc(h.readiness),
        html_esc(i18n::readiness_label(pack.lang, pack.readiness.level)),
    );
    let _ = writeln!(s, "<p class=\"lead\">{}</p>", html_esc(&pack.verdict_headline));

    for w in &pack.readiness.warnings {
        let _ = writeln!(s, "<div class=\"warn\">{}</div>", html_esc(w));
    }

    html_list(&mut s, h.limits, &pack.session_limits);
    html_list(&mut s, h.method, &pack.methodology);

    if !pack.ruled_out.items.is_empty() {
        let _ = writeln!(s, "<h2>{}</h2><ul>", html_esc(h.ruled_out));
        for item in &pack.ruled_out.items {
            let _ = writeln!(s, "<li>&#10003; {}</li>", html_esc(item));
        }
        s.push_str("</ul>\n");
    }

    if !pack.asks.is_empty() {
        let _ = writeln!(s, "<h2>{}</h2><ul>", html_esc(h.asks));
        for a in &pack.asks {
            let _ = writeln!(s, "<li><strong>{}</strong> &mdash; {}", html_esc(&a.summary), html_esc(&a.rationale));
            if !a.evidence_timestamps.is_empty() {
                let ts: Vec<String> = a.evidence_timestamps.iter().map(|t| html_esc(t)).collect();
                let _ = write!(s, " <span class=\"mono\">({})</span>", ts.join(", "));
            }
            s.push_str("</li>\n");
        }
        s.push_str("</ul>\n");
    }

    html_list(&mut s, h.findings, &pack.findings);

    if !pack.points.is_empty() {
        html_points(&mut s, pack);
    }

    html_incidents(&mut s, pack);
    evidence::html(&mut s, pack);
    crate::marks::html(&mut s, pack); // task 0428
    html_list(&mut s, h.security, &pack.security_notes);
    html_list(&mut s, h.free_notes, &pack.free_text_notes);

    s.push_str("</body>\n</html>\n");
    s
}

pub(crate) fn md_cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\n', '\r'], " ")
}

pub(crate) fn html_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}
