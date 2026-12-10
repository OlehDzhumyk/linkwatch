//! The readiness of a run, from the stored events (task 0461): which `EventKind::Readiness` level
//! belongs to the run that holds a time. This file finds facts; the canary rule is
//! `verdict::canary_health`.
//!
//! A run starts with an `EventKind::Start` event. The run writes its readiness when the start
//! check ends, a few seconds after `Start`, and again after a repeat of the check. So:
//!
//! - The level at a time is the newest readiness event at or before it, of the run that holds it.
//! - A run with no readiness event (a run of an older version, a check that did not end) has no
//!   level: the mark is "unknown", never "healthy" with the level of the run before.
//! - Before the first `Start` that was read (retention deleted the start of the run), the level is
//!   the one that the daily summary of an earlier day carries ([`Runs::prior`], review 0435 r2 f6).

use crate::model::{Envelope, EventKind, Record, StartReadiness};
use chrono::{DateTime, Utc};

/// Run marks in time order: when each was written.
pub(crate) type Marks = Vec<(DateTime<Utc>, Mark)>;

/// One fact of a run: its start, or a readiness level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    Start,
    Level(StartReadiness),
}

impl Mark {
    /// The mark of one stored envelope; `None` for every other line.
    pub(crate) fn of(e: &Envelope) -> Option<(DateTime<Utc>, Mark)> {
        match &e.rec {
            Record::Event(EventKind::Start { .. }) => Some((e.ts, Mark::Start)),
            Record::Event(EventKind::Readiness { level }) => Some((e.ts, Mark::Level(*level))),
            _ => None,
        }
    }
}

/// The run facts of a session, or of a part of it.
#[derive(Debug, Default, Clone)]
pub(crate) struct Runs {
    /// The level of the run that holds the first line read, when its `Start` was not read.
    pub(crate) prior: Option<StartReadiness>,
    /// Time order (a stable order: `Readiness` stays after a `Start` of the same second).
    marks: Marks,
}

impl Runs {
    /// Takes one envelope; keeps only `Start` and `Readiness` events.
    pub(crate) fn push(&mut self, e: &Envelope) {
        if let Some(m) = Mark::of(e) {
            self.marks.push(m);
        }
    }

    /// Puts `earlier` marks (of days before the marks held now) in front, in time order.
    pub(crate) fn prepend(&mut self, mut earlier: Marks) {
        earlier.sort_by_key(|(ts, _)| *ts);
        earlier.append(&mut self.marks);
        self.marks = earlier;
    }

    /// The readiness of the run that holds `at`; `None` when that run has none (unknown).
    pub(crate) fn at(&self, at: DateTime<Utc>) -> Option<StartReadiness> {
        match self.marks.iter().rev().find(|(ts, _)| *ts <= at) {
            Some((_, Mark::Level(level))) => Some(*level),
            Some((_, Mark::Start)) => None,
            None => self.prior,
        }
    }
}

#[cfg(test)]
#[path = "readiness_tests.rs"]
mod tests;
