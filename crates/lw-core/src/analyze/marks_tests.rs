//! Task 0428: the mark lookup states what the data shows, in the design order (§1.3).

use super::*;
use crate::model::StartReadiness;
use chrono::{Duration, TimeZone};

fn t(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap() + Duration::seconds(s)
}

/// An open Wi-Fi incident from `t(0)`.
fn wifi() -> MarkIncident<'static> {
    MarkIncident { key: "i-1", start: t(0), end: None, place: "Wi-Fi of wlo1" }
}

struct Case {
    at: i64,
    readiness: Option<StartReadiness>,
    host_stalled: bool,
    alerts: Vec<DateTime<Utc>>,
    trust: TrustLevel,
    measured: bool,
    incidents: Vec<MarkIncident<'static>>,
    bad: Vec<DateTime<Utc>>,
}

impl Default for Case {
    fn default() -> Self {
        Self {
            at: 0,
            readiness: Some(StartReadiness::Go),
            host_stalled: false,
            alerts: vec![],
            trust: TrustLevel::Clean,
            measured: true,
            incidents: vec![],
            bad: vec![],
        }
    }
}

fn run(c: &Case) -> MarkMatch {
    let health = Facts::tick(t(c.at), c.readiness, c.host_stalled, &c.alerts);
    mark_match(&MarkFacts { health, trust: c.trust, measured: c.measured, incidents: &c.incidents, bad_ticks: &c.bad })
}

#[test]
fn a_mark_with_no_bad_tick_says_no_fault_in_en_and_uk() {
    let m = run(&Case { bad: vec![t(-300), t(300)], ..Default::default() });
    assert_eq!((m.outcome, m.incident.as_deref()), (MarkOutcome::NoFault, None));
    assert_eq!(m.msg.code, "mk_no_fault");
    assert_eq!(line(&m, Lang::En), "linkwatch saw no fault at this time.");
    assert_eq!(line(&m, Lang::Uk), "linkwatch не бачив збою в цей час.");
}

#[test]
fn a_mark_inside_an_incident_names_that_incident() {
    let closed = MarkIncident { key: "i-2", start: t(-60), end: Some(t(-10)), place: "the router" };
    for (at, key) in [(0, "i-1"), (-30, "i-2")] {
        let m = run(&Case { at, incidents: vec![closed, wifi()], ..Default::default() });
        assert_eq!((m.outcome, m.incident.as_deref()), (MarkOutcome::InIncident, Some(key)), "at {at}");
    }
    let m = run(&Case { at: 90, incidents: vec![wifi()], ..Default::default() });
    assert_eq!(
        line(&m, Lang::En),
        "This time is inside incident 2026-03-01 12:00:00 UTC, Wi-Fi of wlo1.",
        "an open incident holds a later mark"
    );
    assert_eq!(line(&m, Lang::Uk), "Цей час усередині інциденту 2026-03-01 12:00:00 UTC, Wi-Fi of wlo1.");
}

#[test]
fn the_first_outcome_of_the_design_order_wins() {
    // Not measured comes first, also inside an incident and with the canary not healthy.
    let m = run(&Case { measured: false, host_stalled: true, incidents: vec![wifi()], ..Default::default() });
    assert_eq!(m.outcome, MarkOutcome::NotMeasured);
    // The canary comes before the incident: no network blame, but the incident key stays.
    let m = run(&Case { at: 5, alerts: vec![t(-20)], incidents: vec![wifi()], ..Default::default() });
    assert_eq!((m.outcome, m.incident.as_deref()), (MarkOutcome::CanaryNotHealthy(Reason::HostAlert), Some("i-1")));
    assert_eq!(m.msg.args.get("reason").map(String::as_str), Some("host_alert"));
    let m = run(&Case { trust: TrustLevel::Polluted, ..Default::default() });
    assert_eq!(m.outcome, MarkOutcome::CanaryNotHealthy(Reason::ObserverPolluted), "polluted: every mark");
    // A bad tick 30 s away is near; 31 s is not.
    let m = run(&Case { bad: vec![t(-31), t(30), t(-45)], ..Default::default() });
    assert_eq!((m.outcome, line(&m, Lang::En).as_str()), (MarkOutcome::NearBad(30), "linkwatch saw a short fault 30 s from this time."));
    assert_eq!(run(&Case { bad: vec![t(31)], ..Default::default() }).outcome, MarkOutcome::NoFault);
}

#[test]
fn an_unknown_readiness_is_no_reason_to_distrust_the_mark() {
    let m = run(&Case { readiness: None, ..Default::default() });
    assert_eq!(m.outcome, MarkOutcome::NoFault);
}
