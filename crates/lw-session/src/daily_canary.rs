//! The canary health mark of each outage of a daily summary (task 0435, docs/design/
//! canary-mark-and-stats.md §2.2): the facts that the lines hold, and the one report rule
//! (`verdict::canary_health::report`) over them. This file finds facts; it makes no rule.
//!
//! The day is read alone (`daily`, owner question D10), so a host alert in the 30 s before
//! midnight is not seen on the next day, and one 15 s after midnight not on the day before.
//! The readiness of the run is found in older days of the same session too (no limit of days):
//! it is written once, at the start of a run.

use crate::analyze::TrustLevel;
use crate::model::daily_summary::DailyCanary;
use crate::model::{Envelope, EventKind, Record, StartReadiness, Stream};
use chrono::{DateTime, NaiveDate, Utc};
use lw_core::verdict::canary_health::{self, CanaryHealth, Facts};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// What one session folder gave so far: the readiness events of its closed days that were read,
/// and which days those are. Reason: the daily task builds the days of a session one by one, newest
/// first, and the readiness of a long run sits on its first day. Without this memo day D would read
/// all earlier days again (D x D reads); with it each day is read once per process. A closed day
/// (before today) never gets a new line, so the memo cannot go stale.
#[derive(Default)]
struct Seen {
    days: BTreeSet<NaiveDate>,
    /// Time order.
    readiness: Vec<(DateTime<Utc>, StartReadiness)>,
}

/// Per session folder. Only the folder of one session is read for it; no other session is.
static SEEN: Mutex<BTreeMap<PathBuf, Seen>> = Mutex::new(BTreeMap::new());

/// Forgets the memo of `dir`, as a new process has none (tests).
#[cfg(test)]
pub(crate) fn forget(dir: &Path) {
    SEEN.lock().unwrap_or_else(PoisonError::into_inner).remove(dir);
}

/// The readiness events of one day file set, time order.
fn readiness_of_day(dir: &Path, day: NaiveDate) -> Vec<(DateTime<Utc>, StartReadiness)> {
    let lines = crate::Capped::open(dir, Stream::Events, None, Some(day));
    let lines = lines.take_while(|e| e.ts.date_naive() <= day);
    lines
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::Readiness { level }) => Some((e.ts, level)),
            _ => None,
        })
        .collect()
}

/// What the lines of a day say about the health of the canary.
#[derive(Default)]
pub(crate) struct DayFacts {
    /// Readiness events, time order.
    readiness: Vec<(DateTime<Utc>, StartReadiness)>,
    /// Times of `HostAlert` events.
    host_alerts: Vec<DateTime<Utc>>,
    /// The stall mark of each live verdict change, time order (`VerdictChange::host_stalled`).
    stalls: Vec<(DateTime<Utc>, bool)>,
}

impl DayFacts {
    /// Takes one envelope of the events stream.
    pub(crate) fn push(&mut self, e: &Envelope) {
        let Record::Event(kind) = &e.rec else { return };
        match kind {
            EventKind::HostAlert { .. } => self.host_alerts.push(e.ts),
            EventKind::Readiness { level } => self.readiness.push((e.ts, *level)),
            EventKind::VerdictChange { host_stalled, .. } => self.stalls.push((e.ts, *host_stalled)),
            _ => {}
        }
    }

    /// The number of host alerts of the day.
    pub(crate) fn host_alert_count(&self) -> u32 {
        self.host_alerts.len() as u32
    }

    /// Adds the readiness events of the days before `day` (of `days`, the days with data of this
    /// session): a run writes one at its start, and a run that goes on for weeks gives it to all
    /// its days; a restart within 12 h writes a new one in the same session. No limit of days:
    /// the look stops at the first day of the session.
    pub(crate) fn add_earlier_readiness(&mut self, dir: &Path, day: NaiveDate, days: &[NaiveDate]) {
        let today = Utc::now().date_naive();
        let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        let seen = seen.entry(dir.to_path_buf()).or_default();
        let mut open_days = vec![];
        for d in days.iter().copied().filter(|d| *d < day) {
            if seen.days.contains(&d) {
                continue;
            }
            let found = readiness_of_day(dir, d);
            if d < today {
                seen.days.insert(d);
                seen.readiness.extend(found);
            } else {
                open_days.extend(found);
            }
        }
        seen.readiness.sort_by_key(|(ts, _)| *ts);
        let mut earlier: Vec<_> = seen.readiness.iter().chain(&open_days).filter(|(ts, _)| ts.date_naive() < day).copied().collect();
        earlier.sort_by_key(|(ts, _)| *ts);
        earlier.append(&mut self.readiness);
        self.readiness = earlier;
    }

    /// The readiness of the run that holds `at`: the newest event at or before it.
    pub(crate) fn readiness_at(&self, at: DateTime<Utc>) -> Option<StartReadiness> {
        self.readiness.iter().rev().find(|(ts, _)| *ts <= at).map(|(_, level)| *level)
    }

    /// The host was marked as stalled at `from`, or became so before `to`.
    fn stalled_in(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> bool {
        let at_start = self.stalls.iter().rev().find(|(ts, _)| *ts <= from).is_some_and(|(_, s)| *s);
        at_start || self.stalls.iter().any(|(ts, s)| *s && *ts > from && *ts <= to)
    }

    /// The mark of the outage `from..to` for the report rule; `None` when the readiness is not
    /// recorded and no fact says the canary is not healthy (the file says nothing: unknown).
    pub(crate) fn mark(&self, from: DateTime<Utc>, to: DateTime<Utc>, trust: TrustLevel) -> Option<DailyCanary> {
        let facts = Facts {
            at: from,
            until: to,
            readiness: self.readiness_at(from),
            host_stalled: self.stalled_in(from, to),
            host_alerts: &self.host_alerts,
        };
        match canary_health::report(&facts, trust) {
            CanaryHealth::Healthy => Some(DailyCanary { healthy: true, reason: None }),
            CanaryHealth::NotHealthy(r) => Some(DailyCanary { healthy: false, reason: Some(r.code().into()) }),
            CanaryHealth::Unknown => None,
        }
    }
}
