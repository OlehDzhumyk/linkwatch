//! The daily summary of one UTC day of a session (ADR 0013 D6): `<session>/daily/YYYYMMDD.json`.
//! It outlives the day files, so the statistics view (0429) shows long history.
//!
//! Format rule (the rule of the session format, docs/CONTRACTS.md): a new field is optional; a
//! reader ignores unknown fields; a rename, a removal or a new meaning needs a step of
//! [`DAILY_SCHEMA_VERSION`]. A reader skips a file with a higher `v` and counts it
//! ([`DailyRead::Newer`]). `testdata/compat/daily-v1.json` pins a v1 file.

use crate::Verdict;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// The format version that this build writes and reads. It is not the line version of the
/// session streams (`SCHEMA_VERSION`): the two formats step apart.
pub const DAILY_SCHEMA_VERSION: u32 = 1;

/// The most outages that one file lists; more are counted in `outages_more`. Reason: a bad day
/// can have thousands of micro-outages, and the file must stay small (ADR 0013 D6 rule 3).
pub const DAILY_OUTAGES_MAX: usize = 50;

/// The most hours in `worst_hours` (ADR 0013 D6 rule 3).
pub const DAILY_WORST_HOURS: usize = 3;

/// One UTC day of one session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailySummary {
    pub v: u32,
    pub day: NaiveDate,
    pub session: String,
    /// The linkwatch version that wrote the file.
    pub generator: String,
    /// False when the day has a monitor gap, or is the first or the last day of data.
    pub complete: bool,
    pub paths: Vec<DailyPath>,
    /// Incidents that start on this day, in time order, at most [`DAILY_OUTAGES_MAX`].
    pub outages: Vec<DailyOutage>,
    /// Incidents of the day that are not in `outages` (over the limit).
    #[serde(default)]
    pub outages_more: u32,
    pub blame: DailyBlame,
    pub worst_hours: Vec<DailyHour>,
    pub trust: DailyTrust,
    /// Seconds of the day with no data.
    pub monitor_gaps_s: u64,
}

/// One path in the day. Availability = 1 - `bad_s` / `measured_s`; unmeasured time is in neither.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyPath {
    pub iface: String,
    pub measured_s: f64,
    pub bad_s: f64,
    /// Outages of the path (micro-drops not counted), as the report counts them.
    pub outages: u32,
    pub longest_s: f64,
}

/// One incident of the day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyOutage {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    /// How the incident counts (`network`, `observer`, `inconclusive`, `load`): the snake_case name
    /// of `analyze::IncidentKind`, as the report totals count it. Only `network` is a network
    /// outage; the `verdict` of another kind names a layer, not a network cause.
    pub kind: String,
    /// The layer verdict of the episode that names the incident.
    pub verdict: Verdict,
    /// The attribution of that episode: the snake_case name of `analyze::attribution::Attribution`.
    pub attribution: String,
    /// Its confidence: `low`, `medium` or `high`.
    pub confidence: String,
    /// The paths of the incident, by name.
    pub paths: Vec<String>,
    /// The data of the day starts inside the outage: its real start is on an earlier day.
    pub cut_at_start: bool,
    /// The outage runs to the end of the day (past midnight).
    pub cut_at_end: bool,
}

/// Bad path-seconds of the day by attribution.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DailyBlame {
    pub network_s: f64,
    pub observer_s: f64,
    pub inconclusive_s: f64,
}

/// Bad path-seconds of one UTC hour of the day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyHour {
    pub hour: u8,
    pub bad_s: f64,
}

/// Canary health facts of the day (0435 reads them).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DailyTrust {
    /// The observer trust level of the day: the snake_case name of `analyze::TrustLevel`.
    pub observer_trust: String,
    pub host_alerts: u32,
}

/// What a reader gets from one daily file.
#[derive(Debug, Clone, PartialEq)]
pub enum DailyRead {
    Read(Box<DailySummary>),
    /// A newer format (`v` in it): skipped and counted.
    Newer(u32),
    /// Not a daily summary.
    Malformed,
}

/// Only `v`, to tell a newer file from a broken one.
#[derive(Deserialize)]
struct Head {
    v: u32,
}

/// Whether this build reads a daily file of version `v`.
pub fn daily_readable(v: u32) -> bool {
    v <= DAILY_SCHEMA_VERSION
}

impl DailySummary {
    /// Reads one daily file by the format rule of this module.
    pub fn from_json(bytes: &[u8]) -> DailyRead {
        match serde_json::from_slice::<Head>(bytes) {
            Ok(h) if !daily_readable(h.v) => DailyRead::Newer(h.v),
            Ok(_) => serde_json::from_slice::<DailySummary>(bytes).map_or(DailyRead::Malformed, |s| DailyRead::Read(Box::new(s))),
            Err(_) => DailyRead::Malformed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROZEN_V1: &str = include_str!("../../../testdata/compat/daily-v1.json");

    #[test]
    fn a_frozen_v1_file_loads_and_a_newer_one_is_skipped() {
        let DailyRead::Read(s) = DailySummary::from_json(FROZEN_V1.as_bytes()) else { panic!("the frozen v1 file does not load") };
        assert_eq!((s.v, s.day.to_string(), s.complete), (1, "2026-03-02".to_string(), true));
        assert_eq!(s.paths.len(), 2);
        assert_eq!(s.outages[0].verdict, Verdict::WifiProblem);
        assert!(s.outages[0].cut_at_end);
        assert_eq!(s.outages[0].kind, "network");
        assert_eq!(s.worst_hours[0], DailyHour { hour: 23, bad_s: 60.0 });
        // A newer file: also with a field that this build does not know.
        let v2 = FROZEN_V1.replacen("\"v\": 1", "\"v\": 2", 1).replacen("\"day\"", "\"new_field\": [1], \"day\"", 1);
        assert_eq!(DailySummary::from_json(v2.as_bytes()), DailyRead::Newer(2));
        // An unknown field in a v1 file is ignored.
        let extra = FROZEN_V1.replacen("\"day\"", "\"later_field\": true, \"day\"", 1);
        assert!(matches!(DailySummary::from_json(extra.as_bytes()), DailyRead::Read(_)));
        assert_eq!(DailySummary::from_json(b"[1]"), DailyRead::Malformed);
    }
}
