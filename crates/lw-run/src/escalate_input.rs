//! The one input of the escalation rule (task 0432, docs/ADVISOR.md phase 3). `check` and the run
//! call [`advice`], the web [`advice_of_session`] with the config of the running session: the same
//! files give the same item on each surface.
//!
//! - The incidents: the `outages` of the daily summaries of the window, in every session of the
//!   data dir. A summary is small; no session is loaded and nothing is analysed again.
//!   One read pass per UTC day and data dir: the web asks on every request ([`cache`]).
//! - The ladder: the paths of [`crate::resolve_ifaces`] and the evidence level in force (the
//!   config key, or `deep` from the runtime file).
//! - The accepted codes: `[advisor] accept`.

pub use lw_core::advisor::escalate::{Escalation, Step, limits};
use lw_core::advisor::escalate::{Ladder, PastIncident, escalate};
use lw_core::analyze::attribution::Attribution;
pub use lw_core::analyze::attribution::BlindCause;

use crate::config::Config;
use crate::model::daily_summary::{DailyOutage, daily_file};
use crate::model::{DailyRead, DailySummary, IfaceRole};
use chrono::{DateTime, TimeDelta, Utc};
use std::path::Path;

mod cache;
pub use cache::summary_written;

/// The one suggestion of the escalation rule for the host of `cfg` at `now`, or None.
pub fn advice(cfg: &Config, now: DateTime<Utc>) -> Option<Escalation> {
    let incidents = incidents(&cfg.data_dir, now);
    // No incident: no file read for the paths (a host with nothing blinded pays nothing more).
    if incidents.len() < limits::MIN_INCIDENTS {
        return None;
    }
    escalate(&incidents, &ladder(cfg, now), &cfg.advisor.accept, now)
}

/// The advice of a running session for the web: its config as `meta.json` stores it
/// ([`crate::config_json`]), read with the data dir of the web. A config that this build cannot
/// read gives None.
pub fn advice_of_session(config: &serde_json::Value, data_dir: &Path, now: DateTime<Utc>) -> Option<Escalation> {
    let mut cfg: Config = serde_json::from_value(config.clone()).ok()?;
    cfg.data_dir = data_dir.to_path_buf();
    advice(&cfg, now)
}

/// The paths and the level in force on this host.
fn ladder(cfg: &Config, now: DateTime<Utc>) -> Ladder {
    // Interfaces that were not read count as no path here, although the incidents of past sessions
    // can have one. So the steps for a Wi-Fi path (cable, power save) stay out: nobody knows if this
    // host has that path now. The steps of the evidence level need no path and stay.
    let paths = crate::resolve_ifaces(cfg);
    let has = |role: IfaceRole| paths.iter().any(|(_, r)| *r == role);
    let runtime = crate::level_task::read_runtime(&cfg.data_dir);
    let (level, _) = crate::level_task::effective_level(cfg.evidence.level, runtime.as_deref(), now);
    Ladder { wifi_path: has(IfaceRole::Wifi), wired_path: has(IfaceRole::Ethernet), level }
}

/// The incidents of the window, read once per UTC day and summary write ([`cache`]).
fn incidents(data_dir: &Path, now: DateTime<Utc>) -> Vec<PastIncident> {
    cache::incidents(data_dir, now, || read_incidents(data_dir, now))
}

/// The incidents of the daily summaries of the window in every session of `data_dir`, oldest first.
fn read_incidents(data_dir: &Path, now: DateTime<Utc>) -> Vec<PastIncident> {
    let first = (now - TimeDelta::days(limits::WINDOW_DAYS)).date_naive();
    let days: Vec<_> = first.iter_days().take_while(|d| *d <= now.date_naive()).collect();
    let mut out: Vec<PastIncident> = crate::store::read::sessions(data_dir)
        .iter()
        .flat_map(|(dir, _)| days.iter().filter_map(|d| summary(&daily_file(dir, *d))))
        .flat_map(|s| s.outages.into_iter().filter_map(|o| past(&o)))
        .collect();
    out.sort_by_key(|i| i.start);
    out
}

fn summary(path: &Path) -> Option<DailySummary> {
    match DailySummary::from_json(&std::fs::read(path).ok()?) {
        DailyRead::Read(s) => Some(*s),
        DailyRead::Newer(_) | DailyRead::Malformed => None,
    }
}

/// A stored name of an enum of the report (snake_case), or None for a name this build does not know.
fn parse<T: serde::de::DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(name.to_owned())).ok()
}

/// One stored incident as the rule reads it. A newer attribution name is skipped: it is no
/// `inconclusive` that this build knows.
fn past(o: &DailyOutage) -> Option<PastIncident> {
    let attribution: Attribution = parse(&o.attribution)?;
    let blinds: Vec<BlindCause> = o.blinds.iter().filter_map(|b| parse(b)).collect();
    Some(PastIncident { start: o.start, attribution, blinds })
}

/// The stored name of a blind, as the daily summary and the web name it.
pub fn blind_name(b: BlindCause) -> String {
    serde_json::to_value(b).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

/// The fixture of task 0432 for every surface (`check`, the web, the run): one session with 3
/// incidents on 2026-03-02 (08:00, 12:00, 20:00 UTC) that end `inconclusive`, blinded by a busy
/// channel. The daily file is the frozen v2 file with blinds of lw-model too.
#[cfg(test)]
pub(crate) const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/compat/escalate");

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).map(|t| t.to_utc()).unwrap_or_default()
    }

    /// A config of the fixture data dir with the paths `roles` and the accepted codes, as a user writes it.
    fn cfg(data_dir: &str, roles: &[(&str, &str)], accept: &str) -> Config {
        let mut text = format!("data_dir = {data_dir:?}\n[advisor]\naccept = [{accept}]\n");
        for (name, role) in roles {
            text.push_str(&format!("[[interfaces]]\nname = {name:?}\nrole = {role:?}\n"));
        }
        let c = Config::from_toml(&text).expect("the config parses");
        c.validate().expect("the config is valid");
        c
    }

    const BOTH: &[(&str, &str)] = &[("wlo1", "wifi"), ("eth0", "ethernet")];

    /// (step, blind, incident starts) of the advice, None for no item.
    fn got(c: &Config, now: &str) -> Option<(Step, String, Vec<DateTime<Utc>>)> {
        advice(c, at(now)).map(|e| (e.step, blind_name(e.blind), e.incidents))
    }

    fn starts(times: &[&str]) -> Vec<DateTime<Utc>> {
        times.iter().map(|t| at(&format!("2026-03-02T{t}:00Z"))).collect()
    }

    /// Reject 1: the 3 incidents of the fixture give one `escalate_diagnose` item with its evidence;
    /// 2 in the window give none; an accepted code gives none.
    #[test]
    fn the_fixture_gives_one_diagnose_item_and_two_incidents_or_an_accepted_code_give_none() {
        let next_day = "2026-03-03T00:00:00Z";
        let item = got(&cfg(FIXTURE, BOTH, ""), next_day).expect("one item");
        assert_eq!(item, (Step::Diagnose, "busy_channel".to_string(), starts(&["08:00", "12:00", "20:00"])));
        assert_eq!(item.0.code(), "escalate_diagnose");
        // 7 days after 10:00 the incident of 08:00 left the window (hard case: 1 older than 7 days).
        assert_eq!(got(&cfg(FIXTURE, BOTH, ""), "2026-03-09T10:00:00Z"), None, "2 incidents give none");
        let both = r#""escalate_diagnose", "escalate_deep""#;
        assert_eq!(got(&cfg(FIXTURE, BOTH, both), next_day), None, "accepted codes give none");
    }

    /// The web reads the config of the running session from `meta.json`: the same item.
    #[test]
    fn the_config_of_the_session_gives_the_same_item() {
        let c = cfg("/nowhere", BOTH, "");
        let json = crate::config_json(&c);
        let got = advice_of_session(&json, Path::new(FIXTURE), at("2026-03-03T00:00:00Z")).map(|e| (e.step, e.incidents.len()));
        assert_eq!(got, Some((Step::Diagnose, 3)));
        assert_eq!(advice_of_session(&serde_json::json!({"no_such_key": 1}), Path::new(FIXTURE), at("2026-03-03T00:00:00Z")), None);
    }

    /// The config loads `[advisor] accept = ["escalate_diagnose"]`; the rule then gives no
    /// `escalate_diagnose` (hard case: accepted diagnose while deep is due gives `escalate_deep`).
    #[test]
    fn an_accepted_diagnose_is_never_said() {
        let c = cfg(FIXTURE, BOTH, r#""escalate_diagnose""#);
        let step = got(&c, "2026-03-03T00:00:00Z").map(|g| g.0);
        assert_eq!(step, Some(Step::Deep));
        assert_eq!(step.map(Step::code), Some("escalate_deep"));
    }

    /// Hard cases of the paths: a Wi-Fi path without a cable path gets the free physical step
    /// first; an Ethernet-only host gets no Wi-Fi step; a data dir without incidents gives none.
    #[test]
    fn the_paths_choose_the_first_step_and_no_incident_gives_none() {
        let next_day = "2026-03-03T00:00:00Z";
        let wifi = got(&cfg(FIXTURE, &[("wlo1", "wifi")], ""), next_day).map(|g| g.0);
        assert_eq!(wifi.map(Step::code), Some("no_wired_path"), "free physical step first");
        let accepted = cfg(FIXTURE, &[("wlo1", "wifi")], r#""no_wired_path""#);
        assert_eq!(got(&accepted, next_day).map(|g| g.0), Some(Step::Diagnose));
        let wired = got(&cfg(FIXTURE, &[("eth0", "ethernet")], ""), next_day).map(|g| g.0);
        assert_eq!(wired, Some(Step::Diagnose), "no Wi-Fi step on an Ethernet-only host");
        let empty = tempfile::tempdir().expect("tempdir");
        let none = cfg(&empty.path().display().to_string(), BOTH, "");
        assert_eq!(got(&none, next_day), None, "no incidents");
    }
}
