//! The statistics of a period (task 0429, docs/design/canary-mark-and-stats.md §2): the JSON of
//! `GET /api/stats` and the input of the digest. Sums of the daily summaries only: no field here
//! holds a rule of its own. Codes, not words: a surface translates them.

use crate::model::Verdict;
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;

/// The numbers of one period.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Stats {
    /// `day`, `week`, `month`, `all`.
    pub period: String,
    /// The first and the last UTC day of the period (both included).
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub days: StatsDays,
    /// Per path: availability = 1 - bad / measured, summed over the days (ADR 0013 D6).
    pub paths: Vec<StatsPath>,
    /// Newest first, at most `STATS_OUTAGES_MAX`.
    pub outages: Vec<StatsOutage>,
    /// Outages of the period that are not in `outages` (over the limit here or in a summary).
    pub outages_more: u32,
    pub blame: StatsBlame,
    /// The UTC hours with the most bad seconds, most first.
    pub worst_hours: Vec<StatsHour>,
    /// The change against the previous period; `null` when one of the two periods has less than
    /// `STATS_MIN_COVERAGE` measured time ("not enough data"), and for `all`.
    pub change: Option<StatsChange>,
    /// Summary files of a newer format that were skipped ("N days in a newer format skipped").
    pub newer_skipped: u32,
}

/// The days of the period.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatsDays {
    pub total: u32,
    /// Days with a summary.
    pub measured: u32,
    /// Measured days with a gap, or the first or the last day of a session.
    pub incomplete: u32,
    /// Days with no summary that are over, or have no lines: not measured, never good. A day in
    /// progress is not here.
    pub not_measured: u32,
    /// 1 when the period holds today (UTC) and a session has lines of it but no summary exists
    /// yet: "today, in progress" (task 0522). It shows as a summary after the UTC day ends.
    pub today: u32,
}

/// One path in the period.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatsPath {
    pub iface: String,
    pub measured_s: f64,
    pub bad_s: f64,
    /// `null` when the path has no measured time.
    pub availability_pct: Option<f64>,
    /// Outages of the path, as the report counts them.
    pub outages: u32,
}

/// One outage of a daily summary.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatsOutage {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub duration_s: f64,
    /// `network`, `observer`, `inconclusive`, `load`: how the report counts the incident.
    pub kind: String,
    /// Where: the layer verdict that names the incident.
    pub verdict: Verdict,
    pub paths: Vec<String>,
    /// `healthy`, `not_healthy`, `unknown` (a summary built before the mark, or no readiness).
    pub canary: String,
    /// The reason code when `canary` is `not_healthy`.
    pub canary_reason: Option<String>,
    /// The outage started on an earlier day, or runs past the end of its day.
    pub cut_at_start: bool,
    pub cut_at_end: bool,
}

/// Seconds of outages by who is to blame. Only `network_s` is network downtime: an outage with a
/// canary that is not healthy, or of unknown health, never counts there.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatsBlame {
    pub network_s: f64,
    /// A day of the period has more outages than its summary lists (`outages_more`, at most
    /// `DAILY_OUTAGES_MAX` listed): their seconds are in no sum here, so `network_s` (and each
    /// other sum) is a lower bound. Storing those seconds per kind is a daily-format change after
    /// 1.0 (task 0487).
    pub network_s_lower_bound: bool,
    pub observer_s: f64,
    pub inconclusive_s: f64,
    pub canary_not_healthy_s: f64,
    pub canary_unknown_s: f64,
}

/// Bad seconds of one UTC hour of the day, summed over the period.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatsHour {
    pub hour: u8,
    pub bad_s: f64,
}

/// The change against the previous period of the same kind.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatsChange {
    pub prev_from: NaiveDate,
    pub prev_to: NaiveDate,
    pub paths: Vec<StatsPathChange>,
    pub outages_before: u32,
    pub outages_now: u32,
}

/// The availability of one path in both periods.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatsPathChange {
    pub iface: String,
    pub before_pct: f64,
    pub now_pct: f64,
}
