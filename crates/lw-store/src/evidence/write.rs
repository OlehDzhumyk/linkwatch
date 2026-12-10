//! Builds one bundle from the stored lines of its window and writes it (temp file, then rename).

use super::collect;
use super::cut;
use super::limits::{BUNDLE_TARGET_BYTES, STEP_DOUBLINGS};
use super::redact::{Redactor, Section};
use crate::model::{EVIDENCE_SCHEMA_VERSION, EvidenceBundle, EvidenceKind, EvidenceLive, EvidenceNotSeen, EvidenceWindow, NotSeenWhy};
use chrono::{DateTime, Utc};
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::Value;
use std::io::{self, Write};
use std::path::Path;

/// What one bundle holds besides its lines.
pub(crate) struct Plan<'a> {
    pub key: &'a str,
    pub kind: EvidenceKind,
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub onset: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub live: Option<EvidenceLive>,
    /// The head part written while the incident was open (ADR 0018 D4 rule 3).
    pub head: Option<EvidenceBundle>,
    /// After a crash: the restart time; the span from `end` to it is a `gap` (D4 rule 4).
    pub gap_until: Option<DateTime<Utc>>,
}

/// A gzipped bundle.
pub(crate) struct Built {
    pub gz: Vec<u8>,
    pub over_target: bool,
}

/// The redacted lines per section, with their stored time.
#[derive(Default)]
struct Sections {
    samples: Vec<(DateTime<Utc>, Value)>,
    events: Vec<(DateTime<Utc>, Value)>,
    wifi: Vec<(DateTime<Utc>, Value)>,
    scan: Vec<(DateTime<Utc>, Value)>,
    log_facts: Vec<(DateTime<Utc>, Value)>,
    counters: Vec<(DateTime<Utc>, Value)>,
    host: Vec<(DateTime<Utc>, Value)>,
}

impl Sections {
    fn of(&mut self, s: Section) -> &mut Vec<(DateTime<Utc>, Value)> {
        match s {
            Section::Samples => &mut self.samples,
            Section::Events => &mut self.events,
            Section::Wifi => &mut self.wifi,
            Section::Scan => &mut self.scan,
            Section::LogFacts => &mut self.log_facts,
            Section::Counters => &mut self.counters,
            Section::Host => &mut self.host,
        }
    }

    /// The lines of the head part, before the lines read from day files.
    fn put_head(&mut self, h: &EvidenceBundle) {
        let at = h.window.from;
        let parts = [
            (Section::Samples, &h.samples),
            (Section::Events, &h.events),
            (Section::Wifi, &h.wifi),
            (Section::Scan, &h.scan),
            (Section::LogFacts, &h.log_facts),
            (Section::Counters, &h.counters),
            (Section::Host, &h.host),
        ];
        for (s, v) in parts {
            let list = self.of(s);
            let rest = std::mem::take(list);
            list.extend(v.iter().cloned().map(|v| (at, v)));
            list.extend(rest);
        }
    }
}

/// The lines of `v`, without those inside the middle `cut` when `thin`.
fn keep(v: &[(DateTime<Utc>, Value)], cut: Option<(DateTime<Utc>, DateTime<Utc>)>, thin: bool) -> Vec<Value> {
    v.iter().filter(|(t, _)| !thin || cut.is_none_or(|(a, b)| *t <= a || *t >= b)).map(|(_, v)| v.clone()).collect()
}

fn gzip(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut e = GzEncoder::new(Vec::new(), Compression::default());
    e.write_all(bytes)?;
    e.finish()
}

/// A section with no line in the window is `not_seen` (unknown, never good, D3 rule 1).
fn not_seen(p: &Plan<'_>, b: &EvidenceBundle, sec: &Sections) -> Vec<EvidenceNotSeen> {
    let span = |source: &str, why| EvidenceNotSeen { source: source.into(), from: p.from, to: p.to, why };
    let mut out = Vec::new();
    let all = [
        ("samples", sec.samples.is_empty() && b.aggregates.is_empty()),
        ("events", sec.events.is_empty()),
        ("wifi", sec.wifi.is_empty()),
        ("scan", sec.scan.is_empty()),
        ("log_facts", sec.log_facts.is_empty()),
        ("counters", sec.counters.is_empty()),
        ("host", sec.host.is_empty()),
    ];
    out.extend(all.into_iter().filter(|(_, empty)| *empty).map(|(s, _)| span(s, NotSeenWhy::Gap)));
    // No `evidence_level` event is written by this version (task 0431): the level is unknown.
    out.push(span("levels", NotSeenWhy::NotConfigured));
    if let Some(until) = p.gap_until {
        out.push(EvidenceNotSeen { source: "all".into(), from: p.end, to: until, why: NotSeenWhy::Gap });
    }
    out
}

fn assemble(p: &Plan<'_>, sec: &Sections, lines: &[crate::model::Envelope], step: Option<u64>) -> EvidenceBundle {
    let mid = cut::middle(p.from, p.to, p.onset);
    let (aggregates, cut) = match (mid, step) {
        (Some((a, b)), Some(s)) => {
            let (rows, span) = cut::aggregate(lines, a, b, s);
            (rows, vec![span])
        }
        _ => (Vec::new(), Vec::new()),
    };
    let mut b = EvidenceBundle {
        v: EVIDENCE_SCHEMA_VERSION,
        key: p.key.to_string(),
        kind: p.kind,
        generator: format!("linkwatch {}", env!("CARGO_PKG_VERSION")),
        window: EvidenceWindow { from: p.from, to: p.to, onset: p.onset, end: p.end, cut },
        samples: keep(&sec.samples, mid, true),
        aggregates,
        events: keep(&sec.events, mid, false),
        wifi: keep(&sec.wifi, mid, true),
        scan: keep(&sec.scan, mid, true),
        log_facts: keep(&sec.log_facts, mid, false),
        counters: keep(&sec.counters, mid, true),
        host: keep(&sec.host, mid, true),
        live: p.live.clone(),
        levels: Vec::new(),
        not_seen: Vec::new(),
    };
    b.not_seen = not_seen(p, &b, sec);
    b
}

/// Builds the bundle of `p` from the day files of `session_dir`. Over the target size the middle
/// step doubles, at most [`STEP_DOUBLINGS`] times; then it is over the target.
pub(crate) fn build(session_dir: &Path, p: &Plan<'_>) -> io::Result<Built> {
    let mut lines = collect::lines(session_dir, p.from, p.to);
    let head = p.head.as_ref().filter(|h| !lines.iter().any(|e| e.ts <= h.window.to && matches!(e.rec, crate::model::Record::Sample(_))));
    if let Some(h) = head {
        lines.retain(|e| e.ts > h.window.to);
    }
    let mut red = Redactor::new(&lines);
    let mut sec = Sections::default();
    for e in &lines {
        if let Some((s, v)) = red.line(e) {
            sec.of(s).push((e.ts, v));
        }
    }
    if let Some(h) = head {
        sec.put_head(h);
    }
    let missing = collect::missing_days(session_dir, p.from, p.to);
    let mut step = cut::middle(p.from, p.to, p.onset).map(|(a, b)| cut::first_step(a, b));
    let mut doubled = 0;
    loop {
        let mut b = assemble(p, &sec, &lines, step);
        b.not_seen.extend(missing.iter().cloned());
        let gz = gzip(&serde_json::to_vec(&b).map_err(io::Error::other)?)?;
        let over = gz.len() > BUNDLE_TARGET_BYTES;
        if !over || step.is_none() || doubled == STEP_DOUBLINGS {
            return Ok(Built { gz, over_target: over });
        }
        step = step.map(|s| s * 2);
        doubled += 1;
    }
}

/// Writes `<key><suffix>` in `evidence/`: temp file, fsync, rename.
pub(crate) fn put(session_dir: &Path, name: &str, gz: &[u8]) -> io::Result<()> {
    crate::write_atomic(&super::index::dir_of(session_dir).join(name), gz)
}
