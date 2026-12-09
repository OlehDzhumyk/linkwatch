//! Task 0435: the canary health mark of `GET /api/report`.

use crate::analyze::{ObserverTrust, Report, TrustLevel};
use crate::api::report::build_report;
use crate::api::report_cache::Monitor;
use crate::model::StartReadiness;

fn report(readiness: Option<StartReadiness>, level: TrustLevel) -> Report {
    Report { readiness, observer_trust: ObserverTrust { level, reasons: vec![] }, ..Default::default() }
}

/// The mark of the report as the API sends it: (state, reason).
fn mark(rep: Report) -> serde_json::Value {
    let json = serde_json::to_value(build_report(rep, "s".into(), Monitor::default()).response).unwrap();
    json["canary"].clone()
}

/// A session with `polluted` Observer Trust gives "canary not healthy" with its reason; a clean
/// one with a readiness of `GO` gives "canary healthy"; one with no readiness event is unknown.
#[test]
fn the_report_says_whether_the_canary_was_healthy() {
    let got = |readiness, level| mark(report(readiness, level));
    let (go, clean, polluted) = (Some(StartReadiness::Go), TrustLevel::Clean, TrustLevel::Polluted);
    assert_eq!(got(go, clean), serde_json::json!({"state": "healthy"}));
    assert_eq!(got(Some(StartReadiness::GoWithCaveats), TrustLevel::Caution), serde_json::json!({"state": "healthy"}));
    assert_eq!(got(go, polluted), serde_json::json!({"state": "not_healthy", "reason": "observer_polluted"}));
    assert_eq!(got(Some(StartReadiness::NoGo), clean), serde_json::json!({"state": "not_healthy", "reason": "readiness_no_go"}));
    assert_eq!(got(None, clean), serde_json::json!({"state": "unknown"}), "no readiness event: neither healthy nor not healthy");
    assert_eq!(got(None, polluted), serde_json::json!({"state": "not_healthy", "reason": "observer_polluted"}));
}

/// The mark is part of every report, also the empty one of a session that has no file yet.
#[test]
fn an_empty_report_has_a_mark() {
    assert_eq!(mark(Report::default()), serde_json::json!({"state": "unknown"}));
}
