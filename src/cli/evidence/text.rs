//! The text form of `linkwatch evidence`: it formats the reader JSON, it decides nothing.

use lw_session::evidence::{EvidenceEntryBody, EvidenceListBody, EvidenceViewBody, NEWER_FORMAT, ReportNote};
use serde_json::Value;
use std::fmt::Write as _;
use std::path::Path;

/// The sections of a bundle that the text counts.
const SECTIONS: [&str; 8] = ["samples", "aggregates", "events", "wifi", "scan", "counters", "host", "levels"];

fn stamp(t: chrono::DateTime<chrono::Utc>) -> String {
    t.format("%Y-%m-%d %H:%M:%SZ").to_string()
}

fn length(s: i64) -> String {
    if s >= 3600 { format!("{}h{:02}m", s / 3600, s % 3600 / 60) } else { format!("{}m{:02}s", s / 60, s % 60) }
}

fn yes_no(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// The words of a report note code (ADR 0018 D2 rule 5).
fn report_words(code: &str) -> &'static str {
    [ReportNote::Made, ReportNote::NotMadeYet, ReportNote::NotSummarized, ReportNote::NoIncident]
        .into_iter()
        .find(|n| n.code() == code)
        .map_or("report part unknown", ReportNote::text)
}

fn status(e: &EvidenceEntryBody) -> String {
    match &e.reason {
        Some(r) => format!("{} ({r})", e.status),
        None => e.status.clone(),
    }
}

/// The list: one line per entry.
pub(super) fn list(dir: &Path, body: &EvidenceListBody) -> String {
    let name = dir.file_name().map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into_owned());
    if let Some(v) = body.newer_format {
        return format!("{name}: the evidence index is of a {NEWER_FORMAT} (v {v}): skipped\n");
    }
    if body.entries.is_empty() {
        return format!("{name}: no evidence bundles\n");
    }
    let mut s = format!("{name}: {} evidence entries\n", body.entries.len());
    let _ = writeln!(s, "{:<30} {:<7} {:<21} {:>7} {:<4} {:<24} REPORT", "KEY", "KIND", "START", "LENGTH", "READ", "STATUS");
    for e in &body.entries {
        let len = length((e.to - e.from).num_seconds());
        let (read, st) = (yes_no(e.read), status(e));
        let _ =
            writeln!(s, "{:<30} {:<7} {:<21} {len:>7} {read:<4} {st:<24} {}", e.key, e.kind, stamp(e.onset), report_words(&e.report_note));
    }
    s
}

fn count(bundle: &Value, section: &str) -> usize {
    bundle.get(section).and_then(Value::as_array).map_or(0, Vec::len)
}

fn str_at<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("-")
}

/// The sections of a bundle that was read.
fn bundle_lines(s: &mut String, b: &Value) {
    if let Some(live) = b.get("live") {
        let caused = live.get("network_caused").and_then(Value::as_bool).map_or("unknown", yes_no);
        let _ = writeln!(s, "live: verdict {}, network caused: {caused}", str_at(live, "verdict"));
    }
    let facts = b.get("log_facts").and_then(Value::as_array).cloned().unwrap_or_default();
    let _ = writeln!(s, "log facts: {}", facts.len());
    for f in &facts {
        let _ = writeln!(s, "  {} {}", str_at(f, "ts"), str_at(f, "template"));
    }
    let counts: Vec<String> = SECTIONS.iter().map(|k| format!("{k} {}", count(b, k))).collect();
    let _ = writeln!(s, "lines: {}", counts.join(", "));
    let not_seen = b.get("not_seen").and_then(Value::as_array).cloned().unwrap_or_default();
    if !not_seen.is_empty() {
        let _ = writeln!(s, "not seen:");
        for n in &not_seen {
            let _ = writeln!(s, "  {} {} to {}: {}", str_at(n, "source"), str_at(n, "from"), str_at(n, "to"), str_at(n, "why"));
        }
    }
}

/// One bundle.
pub(super) fn one(v: &EvidenceViewBody) -> String {
    let e = &v.entry;
    let mut s = format!("key: {}\nkind: {}\nstatus: {}\nread: {}\n", e.key, e.kind, status(e), yes_no(e.read));
    let _ = writeln!(s, "window: {} to {} (onset {})", stamp(e.from), stamp(e.to), stamp(e.onset));
    match &e.report {
        Some(r) => {
            let verdict = serde_json::to_value(r.verdict).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
            let _ = writeln!(s, "report: {verdict}, {}, {} confidence", r.attribution, r.confidence);
        }
        None => {
            let _ = writeln!(s, "report: {}", report_words(&e.report_note));
        }
    }
    let paths: Vec<String> = v.layers.iter().map(|l| format!("{} {}", l.iface, l.state.map_or("-", |st| st.as_str()))).collect();
    if !paths.is_empty() {
        let _ = writeln!(s, "paths: {}", paths.join(", "));
    }
    match (v.bundle_state.as_str(), &v.bundle) {
        ("read", Some(b)) => bundle_lines(&mut s, b),
        ("newer_format", _) => {
            let _ = writeln!(s, "bundle: {NEWER_FORMAT} (v {}): skipped", v.newer_format.unwrap_or_default());
        }
        ("malformed", _) => s.push_str("bundle: the file cannot be read\n"),
        _ => s.push_str("bundle: no file\n"),
    }
    s
}
