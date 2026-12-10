//! The evidence section of a pack in text, Markdown and HTML (task 0427 part b). It formats the
//! [`SupportEvidence`] rows; which fields an audience gets is decided in `crate::evidence`.

use super::html_esc;
use crate::SupportPack;
use crate::evidence::SupportEvidence;
use crate::i18n::{EvidenceWords, evidence_words};
use chrono::{DateTime, Utc};
use std::fmt::Write;

/// The ticket text lists at most this many bundles, each with at most this many log facts.
const SHORT_BUNDLES: usize = 5;
const SHORT_FACTS: usize = 3;

fn stamp(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M:%S UTC").to_string()
}

/// `start – end; wlo1: lan_down, eth0: no bad state`, or the note of a bundle that was not read.
fn summary(e: &SupportEvidence, w: &EvidenceWords) -> String {
    let span = match e.end {
        Some(end) => format!("{} – {}", stamp(e.start), stamp(end)),
        None => stamp(e.start),
    };
    let paths: Vec<String> = e.paths.iter().map(|p| format!("{}: {}", p.iface, p.state.map_or(w.no_state, |s| s.as_str()))).collect();
    let note = match e.note.as_deref() {
        Some("newer_format") => Some(w.newer_format),
        Some("malformed") => Some(w.malformed),
        Some(_) => Some(w.missing),
        None => None,
    };
    let mut s = format!("{} ({}): {span}", e.key, e.kind);
    if !paths.is_empty() {
        let _ = write!(s, "; {}", paths.join(", "));
    }
    if let Some(n) = note {
        let _ = write!(s, "; {n}");
    }
    s
}

fn facts(e: &SupportEvidence, most: usize) -> String {
    e.log_facts.iter().take(most).map(|f| format!("{} {}", f.template, stamp(f.ts))).collect::<Vec<_>>().join("; ")
}

/// The detail lines of one bundle: log facts, then samples and events (`--evidence`).
fn details(e: &SupportEvidence, w: &EvidenceWords) -> Vec<String> {
    let mut out = Vec::new();
    if !e.log_facts.is_empty() {
        out.push(format!("{}: {}", w.log_facts, facts(e, usize::MAX)));
    }
    if let Some(samples) = &e.samples {
        let s: Vec<String> = samples.iter().map(|x| format!("{} {} {}", stamp(x.ts), x.iface, x.state.as_str())).collect();
        out.push(format!("{}: {}", w.samples, s.join("; ")));
    }
    if let Some(events) = &e.events {
        let s: Vec<String> = events.iter().map(|x| format!("{} {}", stamp(x.ts), x.kind)).collect();
        out.push(format!("{}: {}", w.events, s.join("; ")));
    }
    out
}

fn bundle_json(e: &SupportEvidence) -> Option<String> {
    e.bundle.as_ref().and_then(|b| serde_json::to_string_pretty(b).ok())
}

/// The ticket text part: one line per bundle, with its first log facts.
pub(super) fn short(pack: &SupportPack) -> String {
    let Some(ev) = &pack.evidence else { return String::new() };
    let w = evidence_words(pack.lang);
    let mut s = format!("\n{}:\n", w.heading);
    for e in ev.iter().take(SHORT_BUNDLES) {
        let _ = writeln!(s, "- {}", summary(e, &w));
        if !e.log_facts.is_empty() {
            let _ = writeln!(s, "  {}: {}", w.log_facts, facts(e, SHORT_FACTS));
        }
    }
    s
}

pub(super) fn markdown(s: &mut String, pack: &SupportPack) {
    let Some(ev) = &pack.evidence else { return };
    let w = evidence_words(pack.lang);
    let _ = writeln!(s, "\n## {}\n", w.heading);
    for e in ev {
        let _ = writeln!(s, "- {}", super::md_cell(&summary(e, &w)));
        for d in details(e, &w) {
            let _ = writeln!(s, "  - {}", super::md_cell(&d));
        }
        if let Some(json) = bundle_json(e) {
            let _ = writeln!(s, "  - {}:\n\n```json\n{json}\n```\n", w.bundle);
        }
    }
}

pub(super) fn html(s: &mut String, pack: &SupportPack) {
    let Some(ev) = &pack.evidence else { return };
    let w = evidence_words(pack.lang);
    let _ = writeln!(s, "<h2>{}</h2><ul>", html_esc(w.heading));
    for e in ev {
        let _ = write!(s, "<li>{}", html_esc(&summary(e, &w)));
        let d = details(e, &w);
        if !d.is_empty() {
            s.push_str("<ul>");
            for line in d {
                let _ = write!(s, "<li>{}</li>", html_esc(&line));
            }
            s.push_str("</ul>");
        }
        if let Some(json) = bundle_json(e) {
            let _ = write!(s, "<details><summary>{}</summary><pre>{}</pre></details>", html_esc(w.bundle), html_esc(&json));
        }
        s.push_str("</li>\n");
    }
    s.push_str("</ul>\n");
}
