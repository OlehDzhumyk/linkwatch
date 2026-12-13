//! The canary health mark of each outage of a daily summary (task 0435, docs/design/
//! canary-mark-and-stats.md §2.2): the facts that the lines hold, and the one report rule
//! (`verdict::canary_health::report`) over them. This file finds facts; it makes no rule.
//!
//! The day is read alone (`daily`, owner question D10), so a host alert in the 30 s before
//! midnight is not seen on the next day, and one 15 s after midnight not on the day before.
//! The readiness of the run is found in older days of the same session too (no limit of days):
//! the run writes it when its start check ends (`readiness`, task 0461). When retention deleted the
//! day of the start of the run, the daily summary of an earlier day carries it (review 0435 r2 f6).

use crate::analyze::TrustLevel;
use crate::model::daily_summary::DailyCanary;
use crate::model::{DailyRead, DailySummary, Envelope, EventKind, Record, StartReadiness, Stream};
use crate::readiness::{Mark, Marks, Runs};
use chrono::{DateTime, NaiveDate, Utc};
use lw_core::verdict::canary_health::{self, CanaryHealth, Facts};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// What one session folder gave so far: the run marks (`Start`, `Readiness`) of its closed days
/// that were read, and which days those are. Reason: the daily task builds the days of a session
/// one by one, newest first, and the readiness of a long run sits on its first day. Without this
/// memo day D would read all earlier days again (D x D reads); with it each day is read once per
/// process. A closed day (before today) never gets a new line, so the memo cannot go stale.
#[derive(Default)]
struct Seen {
    days: BTreeSet<NaiveDate>,
    /// Time order.
    marks: Marks,
    /// When this folder was last asked for ([`SEEN_SESSIONS_MAX`]).
    used: u64,
}

/// The most session folders in the memo; the one asked for least recently goes first. Reason: the
/// daily task builds one session after the other, so a closed session is not asked for again;
/// a memo without a limit keeps every session of the process until it ends (review 0435 r2 f7).
const SEEN_SESSIONS_MAX: usize = 4;

/// Per session folder, with the counter of asks. Only the folder of one session is read for it.
static SEEN: Mutex<(u64, BTreeMap<PathBuf, Seen>)> = Mutex::new((0, BTreeMap::new()));

/// Forgets the memo of `dir`, as a new process has none (tests).
#[cfg(test)]
pub(crate) fn forget(dir: &Path) {
    SEEN.lock().unwrap_or_else(PoisonError::into_inner).1.remove(dir);
}

/// The run marks of one day file set, time order.
fn marks_of_day(dir: &Path, day: NaiveDate) -> Marks {
    let lines = crate::Capped::open(dir, Stream::Events, None, Some(day));
    lines.take_while(|e| e.ts.date_naive() <= day).filter_map(|e| Mark::of(&e)).collect()
}

/// The days of `days` before `day` that the memo of `dir` does not hold yet. Drops the folders
/// that are gone (retention) and the least recently asked ones over [`SEEN_SESSIONS_MAX`].
fn days_to_read(dir: &Path, day: NaiveDate, days: &[NaiveDate]) -> Vec<NaiveDate> {
    let mut guard = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let (clock, map) = &mut *guard;
    *clock += 1;
    map.retain(|d, _| d.is_dir());
    let seen = map.entry(dir.to_path_buf()).or_default();
    seen.used = *clock;
    let todo = days.iter().copied().filter(|d| *d < day && !seen.days.contains(d)).collect();
    while map.len() > SEEN_SESSIONS_MAX {
        let Some(oldest) = map.iter().min_by_key(|(_, s)| s.used).map(|(d, _)| d.clone()) else { break };
        map.remove(&oldest);
    }
    todo
}

/// Keeps the marks of the closed days that were read and gives every mark of `dir` before `day`:
/// the memo, and the open days of `read`.
fn remember(dir: &Path, day: NaiveDate, read: Vec<(NaiveDate, Marks)>) -> Marks {
    let today = Utc::now().date_naive();
    let mut guard = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let seen = guard.1.entry(dir.to_path_buf()).or_default();
    let mut open = vec![];
    for (d, found) in read {
        if d >= today {
            open.extend(found);
        } else if seen.days.insert(d) {
            seen.marks.extend(found);
        }
    }
    seen.marks.sort_by_key(|(ts, _)| *ts);
    seen.marks.iter().copied().chain(open).filter(|(ts, _)| ts.date_naive() < day).collect()
}

/// The readiness that the daily summary of the day before `first_day` carries: the run in force at
/// the end of that day, whose start may be deleted. Only that day: a session has data on every
/// day from its start (a restart that continues it comes within 12 h), so an older summary can
/// hold the level of an earlier run when the summaries after it are missing (task 0481 f5).
fn carried(dir: &Path, first_day: NaiveDate) -> Option<StartReadiness> {
    let bytes = std::fs::read(crate::daily::path(dir, first_day.pred_opt()?)).ok()?;
    match DailySummary::from_json(&bytes) {
        DailyRead::Read(s) => s.readiness,
        DailyRead::Newer(_) | DailyRead::Malformed => None,
    }
}

/// What the lines of a day say about the health of the canary.
#[derive(Default)]
pub(crate) struct DayFacts {
    /// The run marks (`Start`, `Readiness`) of the session up to this day.
    runs: Runs,
    /// Times of the `HostAlert` events that count for the canary (`HostAlertKind::affects_canary`).
    host_alerts: Vec<DateTime<Utc>>,
    /// All `HostAlert` events of the day, of every kind (the trust line of the summary).
    host_alert_total: u32,
    /// The stall mark of each live verdict change, time order (`VerdictChange::host_stalled`).
    stalls: Vec<(DateTime<Utc>, bool)>,
}

impl DayFacts {
    /// Takes one envelope of the events stream.
    pub(crate) fn push(&mut self, e: &Envelope) {
        let Record::Event(kind) = &e.rec else { return };
        match kind {
            EventKind::HostAlert { alert, .. } => {
                self.host_alert_total += 1;
                if alert.affects_canary() {
                    self.host_alerts.push(e.ts);
                }
            }
            EventKind::Start { .. } | EventKind::Readiness { .. } => self.runs.push(e),
            EventKind::VerdictChange { host_stalled, .. } => self.stalls.push((e.ts, *host_stalled)),
            _ => {}
        }
    }

    /// The number of host alerts of the day.
    pub(crate) fn host_alert_count(&self) -> u32 {
        self.host_alert_total
    }

    /// Adds the run marks of the days before `day` (of `days`, the days with data of this
    /// session): a run writes its readiness at its start, and a run that goes on for weeks gives
    /// it to all its days. No limit of days: the look stops at the first day of the session. The
    /// day files are read outside the lock of the memo (review 0435 r2 f7).
    pub(crate) fn add_earlier_readiness(&mut self, dir: &Path, day: NaiveDate, days: &[NaiveDate]) {
        let read = days_to_read(dir, day, days).into_iter().map(|d| (d, marks_of_day(dir, d))).collect();
        self.runs.prepend(remember(dir, day, read));
        if let Some(first) = days.first() {
            self.runs.prior = carried(dir, *first);
        }
    }

    /// The readiness of the run in force at `at` (the daily summary carries it at the day end).
    pub(crate) fn readiness_at(&self, at: DateTime<Utc>) -> Option<StartReadiness> {
        self.runs.at(at)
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
            readiness: self.runs.at(from),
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
