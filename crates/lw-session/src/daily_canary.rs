//! The canary health mark of each outage of a daily summary (task 0435, docs/design/
//! canary-mark-and-stats.md §2.2): the facts that the lines hold, and the one report rule
//! (`verdict::canary_health::report`) over them. This file finds facts; it makes no rule.
//!
//! The day is read alone (`daily`, owner question D10), so a host alert in the 30 s before
//! midnight is not seen on the next day, and one 15 s after midnight not on the day before.
//! The readiness of the run is found in older days too: it is written once, at the start.

use crate::analyze::TrustLevel;
use crate::model::daily_summary::DailyCanary;
use crate::model::{Envelope, EventKind, Record, StartReadiness, Stream};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use lw_core::verdict::canary_health::{self, CanaryHealth, Facts};
use std::path::Path;

/// How many days before the day the readiness event is looked for. Reason: a run that goes on
/// longer without a restart gives "canary health unknown", never a wrong mark, and the look stays
/// a bounded read of small event files.
pub(crate) const READINESS_LOOKBACK_DAYS: i64 = 14;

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

    /// Adds the newest readiness event of the days before `day` (of `days`, the days with data):
    /// the run that holds the day started there.
    pub(crate) fn add_earlier_readiness(&mut self, dir: &Path, day: NaiveDate, days: &[NaiveDate]) {
        let from = day - Duration::days(READINESS_LOOKBACK_DAYS);
        for d in days.iter().rev().filter(|d| **d < day && **d >= from) {
            let lines = crate::Capped::open(dir, Stream::Events, None, Some(*d));
            let last = lines.take_while(|e| e.ts.date_naive() <= *d).filter_map(|e| match e.rec {
                Record::Event(EventKind::Readiness { level }) => Some((e.ts, level)),
                _ => None,
            });
            if let Some(found) = last.last() {
                self.readiness.insert(0, found);
                return;
            }
        }
    }

    /// The readiness of the run that holds `at`: the newest event at or before it.
    fn readiness_at(&self, at: DateTime<Utc>) -> Option<StartReadiness> {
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
