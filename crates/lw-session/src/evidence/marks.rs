//! The marks of a session and what linkwatch saw at each (task 0428, docs/design/
//! canary-mark-and-stats.md §1.2 and §1.3). The marks are `mark` events of the events stream (ADR
//! 0018 option a). This file finds facts in the stored lines and the report; the rule is
//! `lw_core::marks::mark_match` (it calls the 0435 report rule). It makes no rule.
//!
//! The note is person text. [`MarkRow::without_note`] takes it away; every surface that is not for
//! the owner role or the `admin` pack calls it (§1.2 rule 2).

use crate::analyze::Report;
use crate::model::{Envelope, EventKind, Mark, MarkSource, Msg, Record};
use crate::readiness::Runs;
use chrono::{DateTime, TimeDelta, Utc};
use lw_core::marks::limits::MARK_NEAR_S;
use lw_core::marks::{MarkFacts, MarkIncident, mark_match};
use lw_core::report_marks::MarkCell;
use lw_core::verdict::canary_health::Facts;
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

/// Limits of the facts of a mark.
pub mod limits {
    /// A sample line of any path this near to the mark (s, both sides) means linkwatch measured at
    /// the mark time. Reason: 5 ticks of the default 1 s; a longer hole is a monitor gap, and a
    /// mark in it is `not_measured`, never `no_fault`.
    pub const MARK_MEASURED_S: i64 = 5;
}
use limits::MARK_MEASURED_S;

mod cache;
pub use cache::{MarkCache, ReadCount};

/// One mark and what linkwatch saw at its time (`ReportResponse.marks`, `GET /api/marks`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct MarkRow {
    pub id: String,
    pub at: DateTime<Utc>,
    pub source: MarkSource,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    // Absent in the JSON when false: optional in the binding too (review 0428 r1 f6).
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub late: bool,
    /// The note: only for the owner role and the `admin` pack (§1.2 rule 2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// `lw_core::marks::MarkOutcome::code`.
    pub outcome: String,
    /// The key of the incident that holds the mark time (`<iface>-<YYYYMMDDTHHMMSSZ of start>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incident: Option<String>,
    /// The line: English text and code (`mk_*`); a surface translates the code.
    pub msg: Msg,
}

impl MarkRow {
    /// The row for a reader that is not the owner: no note.
    pub fn without_note(mut self) -> Self {
        self.note = None;
        self
    }

    /// The row of the "Marks" table of the Markdown report (review 0428 r1 f3): no note, by type.
    pub fn cell(&self) -> MarkCell {
        MarkCell { at: self.at, source: self.source, late: self.late, msg: self.msg.clone() }
    }
}

/// What the events of a session say: the marks and the canary facts.
#[derive(Default)]
struct EventFacts {
    marks: Vec<Mark>,
    runs: Runs,
    host_alerts: Vec<DateTime<Utc>>,
    /// The stall mark of each live verdict change, time order.
    stalls: Vec<(DateTime<Utc>, bool)>,
}

impl EventFacts {
    /// The facts of the event lines `envs` (any order of days; a repeated mark line is one mark).
    fn of<'a>(envs: impl IntoIterator<Item = &'a Envelope>) -> Self {
        let mut f = Self::default();
        let mut ids = BTreeSet::new();
        for e in envs {
            let Record::Event(kind) = &e.rec else { continue };
            match kind {
                EventKind::Mark(m) if ids.insert(m.id.clone()) => f.marks.push(m.clone()),
                EventKind::HostAlert { alert, .. } if alert.affects_canary() => f.host_alerts.push(e.ts),
                EventKind::Start { .. } | EventKind::Readiness { .. } => f.runs.push(e),
                EventKind::VerdictChange { host_stalled, .. } => f.stalls.push((e.ts, *host_stalled)),
                _ => {}
            }
        }
        f.marks.sort_by_key(|m| m.at);
        f
    }

    /// The host was marked as stalled within [`MARK_NEAR_S`] of `at`.
    fn stalled_near(&self, at: DateTime<Utc>) -> bool {
        let (from, to) = (at - TimeDelta::seconds(MARK_NEAR_S), at + TimeDelta::seconds(MARK_NEAR_S));
        let at_start = self.stalls.iter().rev().find(|(ts, _)| *ts <= from).is_some_and(|(_, s)| *s);
        at_start || self.stalls.iter().any(|(ts, s)| *s && *ts > from && *ts <= to)
    }
}

/// The sample times near the marks: every line, and the lines with a bad state.
#[derive(Debug, Default, Clone)]
struct SampleFacts {
    seen: Vec<DateTime<Utc>>,
    bad: Vec<DateTime<Utc>>,
}

impl SampleFacts {
    /// Adds the facts of `other` (the window of another mark).
    fn add(&mut self, other: &Self) {
        self.seen.extend_from_slice(&other.seen);
        self.bad.extend_from_slice(&other.bad);
    }

    fn measured(&self, at: DateTime<Utc>) -> bool {
        self.seen.iter().any(|t| (*t - at).abs() <= TimeDelta::seconds(MARK_MEASURED_S))
    }
}

/// The incident key of an episode of `iface` from `start`.
pub fn incident_key(iface: &str, start: DateTime<Utc>) -> String {
    format!("{iface}-{}", start.format("%Y%m%dT%H%M%SZ"))
}

/// The marks of the session in `dir`, time order.
pub fn marks(dir: &Path) -> Vec<Mark> {
    MarkCache::default().marks(dir)
}

/// Each mark of the session in `dir` with what linkwatch saw at its time; `rep` is the report of
/// the same session. With the note: the caller takes it away for a reader that is not the owner.
/// One build; the running report keeps a [`MarkCache`].
pub fn mark_rows(dir: &Path, rep: &Report) -> Vec<MarkRow> {
    MarkCache::default().rows(dir, rep)
}

/// The rows of the marks of `ev` from the facts.
fn rows_of(ev: &EventFacts, samples: &SampleFacts, rep: &Report) -> Vec<MarkRow> {
    let keys: Vec<(String, String)> =
        rep.episodes.iter().map(|e| (incident_key(&e.iface, e.start), format!("{} ({})", e.iface, e.cause.as_str()))).collect();
    let incidents: Vec<MarkIncident<'_>> =
        rep.episodes.iter().zip(&keys).map(|(e, (key, place))| MarkIncident { key, start: e.start, end: Some(e.end), place }).collect();
    ev.marks
        .iter()
        .map(|m| {
            let health = Facts::tick(m.at, ev.runs.at(m.at), ev.stalled_near(m.at), &ev.host_alerts);
            let facts = MarkFacts {
                health,
                trust: rep.observer_trust.level,
                measured: samples.measured(m.at),
                incidents: &incidents,
                bad_ticks: &samples.bad,
            };
            let found = mark_match(&facts);
            MarkRow {
                id: m.id.clone(),
                at: m.at,
                source: m.source,
                late: m.late,
                note: m.note.clone(),
                outcome: found.outcome.code().into(),
                incident: found.incident,
                msg: found.msg,
            }
        })
        .collect()
}
