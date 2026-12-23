//! The daily summary of one UTC day of a session (ADR 0013 D6): `<session>/daily/YYYYMMDD.json`.
//! It outlives the day files, so the statistics view (0429) shows long history.
//!
//! Format rule (the rule of the session format, docs/CONTRACTS.md): a new field is optional; a
//! reader ignores unknown fields; a rename, a removal or a new meaning needs a step of
//! [`DAILY_SCHEMA_VERSION`]. A reader skips a file with a higher `v` and counts it
//! ([`DailyRead::Newer`]). `testdata/compat/daily-v1.json` pins a v1 file.

use crate::{StartReadiness, Verdict};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// The format version that this build writes and reads. It is not the line version of the
/// session streams (`SCHEMA_VERSION`): the two formats step apart. Version 2 adds
/// [`DailyOutage::canary`] (task 0435): the catch-up builds every day again whose day files exist.
pub const DAILY_SCHEMA_VERSION: u32 = 2;

/// The most outages that one file lists; more are counted in `outages_more`. Reason: a bad day
/// can have thousands of micro-outages, and the file must stay small (ADR 0013 D6 rule 3).
pub const DAILY_OUTAGES_MAX: usize = 50;

/// The most hours in `worst_hours` (ADR 0013 D6 rule 3).
pub const DAILY_WORST_HOURS: usize = 3;

/// The folder of the daily summaries in a session folder.
pub const DAILY_DIR: &str = "daily";

/// The file of the summary of `day` in the session folder `dir`: the writer (lw-session) and the
/// readers that cannot load a session (the escalation input of lw-run, task 0432) use this one path.
pub fn daily_file(dir: &std::path::Path, day: NaiveDate) -> std::path::PathBuf {
    dir.join(DAILY_DIR).join(format!("{}.json", day.format("%Y%m%d")))
}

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
    /// The readiness of the run in force at the end of the day (task 0461, review 0435 r2 f6):
    /// the build of a later day reads it when retention deleted the day files that hold the start
    /// of that run. Absent in an older file and when that run has no readiness event: unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readiness: Option<StartReadiness>,
}

/// One path in the day. Availability = 1 - `bad_s` / `measured_s`; unmeasured time is in neither.
/// The three optional parts (task 0470) say why time was not measured; they are absent in a file
/// written before them: its unmeasured time has an unknown reason, never good.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyPath {
    pub iface: String,
    pub measured_s: f64,
    pub bad_s: f64,
    /// Outages of the path (micro-drops not counted), as the report counts them.
    pub outages: u32,
    pub longest_s: f64,
    /// Seconds without link or address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_link_s: Option<f64>,
    /// Seconds without a probe result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_result_s: Option<f64>,
    /// Seconds of measuring-host (observer) episodes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observer_s: Option<f64>,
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
    #[serde(flatten, with = "crate::model::verdict_stored::verdict")]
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
    /// The canary health at the outage (task 0435, docs/design/canary-mark-and-stats.md §2.2): the
    /// report rule of `verdict::canary_health`. Absent in a v1 file and when the readiness at the
    /// start of the run is not recorded: a reader says "canary health unknown", never healthy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canary: Option<DailyCanary>,
    /// The blinds of the episode that names the incident (task 0432): the snake_case names of
    /// `analyze::attribution::BlindCause`, each once. Empty in an older file and when nothing
    /// blinded the incident. A reader keeps a name that it does not know.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blinds: Vec<String>,
}

/// The canary health mark of one outage; also the live mark of the Now view and of an outage
/// alert (task 0461). No mark (`None` where it is optional) is "canary health unknown".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DailyCanary {
    pub healthy: bool,
    /// The code of the reason when `healthy` is false (`verdict::canary_health::Reason::code`).
    /// A reader keeps a code that it does not know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reason: Option<String>,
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
    const FROZEN_V2: &str = include_str!("../../../testdata/compat/daily-v2.json");
    const FROZEN_V2_COVERAGE: &str = include_str!("../../../testdata/compat/daily-v2-coverage.json");
    /// The fixture of task 0432 too (`escalate_input`, `check`, the web): 3 inconclusive incidents
    /// that a busy channel blinded.
    const FROZEN_V2_BLINDS: &str = include_str!("../../../testdata/compat/escalate/20260301-120000/daily/20260302.json");

    #[test]
    fn a_frozen_v1_file_loads_and_a_newer_one_is_skipped() {
        let DailyRead::Read(s) = DailySummary::from_json(FROZEN_V1.as_bytes()) else { panic!("the frozen v1 file does not load") };
        assert_eq!((s.v, s.day.to_string(), s.complete), (1, "2026-03-02".to_string(), true));
        assert_eq!(s.paths.len(), 2);
        assert_eq!(s.outages[0].verdict, Verdict::WifiProblem);
        assert!(s.outages[0].cut_at_end);
        assert_eq!(s.outages[0].kind, "network");
        assert_eq!(s.worst_hours[0], DailyHour { hour: 23, bad_s: 60.0 });
        assert_eq!(s.outages[0].canary, None, "a v1 file has no canary mark: unknown, never healthy");
        // A newer file: also with a field that this build does not know.
        let newer = FROZEN_V2.replacen("\"v\": 2", "\"v\": 3", 1).replacen("\"day\"", "\"new_field\": [1], \"day\"", 1);
        assert_eq!(DailySummary::from_json(newer.as_bytes()), DailyRead::Newer(3));
        // An unknown field in a v1 file is ignored.
        let extra = FROZEN_V1.replacen("\"day\"", "\"later_field\": true, \"day\"", 1);
        assert!(matches!(DailySummary::from_json(extra.as_bytes()), DailyRead::Read(_)));
        assert_eq!(DailySummary::from_json(b"[1]"), DailyRead::Malformed);
    }

    #[test]
    fn a_frozen_v2_file_loads_with_its_canary_marks() {
        let DailyRead::Read(s) = DailySummary::from_json(FROZEN_V2.as_bytes()) else { panic!("the frozen v2 file does not load") };
        assert_eq!((s.v, s.day.to_string()), (2, "2026-03-02".to_string()));
        let marks: Vec<_> = s.outages.iter().map(|o| o.canary.clone()).collect();
        let bad = DailyCanary { healthy: false, reason: Some("host_alert".into()) };
        assert_eq!(marks, vec![Some(DailyCanary { healthy: true, reason: None }), Some(bad), None]);
        // A v2 file read back by this build writes the same marks.
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(DailySummary::from_json(json.as_bytes()), DailyRead::Read(s));
    }

    /// Task 0432: `blinds` is additive. A file without it (every file before it) loads with none;
    /// the frozen file with it keeps its names, also one this build does not know.
    #[test]
    fn the_blinds_of_an_outage_are_optional_in_v2() {
        let DailyRead::Read(old) = DailySummary::from_json(FROZEN_V2.as_bytes()) else { panic!("v2") };
        assert!(old.outages.iter().all(|o| o.blinds.is_empty()), "an older file has no blinds");
        assert!(!serde_json::to_string(&old).unwrap().contains("blinds"), "no blind stays absent");
        let DailyRead::Read(s) = DailySummary::from_json(FROZEN_V2_BLINDS.as_bytes()) else { panic!("v2 with blinds") };
        assert_eq!(s.v, 2, "no version step");
        let blinds: Vec<Vec<&str>> = s.outages.iter().map(|o| o.blinds.iter().map(String::as_str).collect()).collect();
        assert_eq!(blinds, [["busy_channel"]; 3]);
        let newer = FROZEN_V2_BLINDS.replacen("\"busy_channel\"", "\"a_later_blind\"", 1);
        let DailyRead::Read(n) = DailySummary::from_json(newer.as_bytes()) else { panic!("an unknown blind name") };
        assert_eq!(n.outages[0].blinds, ["a_later_blind"]);
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(DailySummary::from_json(json.as_bytes()), DailyRead::Read(s));
    }

    /// Task 0470: the reasons of the unmeasured time are optional fields of v2. A file without them
    /// reads `None` (reason unknown); a file with them keeps them when it is written again.
    #[test]
    fn the_reasons_of_unmeasured_time_are_optional_in_v2() {
        let DailyRead::Read(old) = DailySummary::from_json(FROZEN_V2.as_bytes()) else { panic!("v2") };
        assert!(old.paths.iter().all(|p| (p.no_link_s, p.no_result_s, p.observer_s) == (None, None, None)));
        let DailyRead::Read(s) = DailySummary::from_json(FROZEN_V2_COVERAGE.as_bytes()) else { panic!("v2 with coverage") };
        assert_eq!(s.v, 2, "no version step");
        let eth = s.paths.iter().find(|p| p.iface == "eth0").expect("eth0");
        assert_eq!((eth.measured_s, eth.no_link_s, eth.no_result_s, eth.observer_s), (72_000.0, Some(14_400.0), Some(0.0), Some(0.0)));
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(DailySummary::from_json(json.as_bytes()), DailyRead::Read(s));
        assert!(!serde_json::to_string(&old).unwrap().contains("no_link_s"), "an absent reason stays absent");
    }
}
