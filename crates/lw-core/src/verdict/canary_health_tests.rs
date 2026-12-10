//! Task 0435: the canary health rule. Plain values in, the mark out.

use super::canary_health::*;
use crate::analyze::{HOST_NEAR_AFTER_S, TrustLevel};
use crate::model::StartReadiness::{self, Go, GoWithCaveats, NoGo};
use chrono::{DateTime, Duration, Utc};

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default()
}

fn facts<'a>(readiness: Option<StartReadiness>, host_stalled: bool, alerts: &'a [DateTime<Utc>]) -> Facts<'a> {
    Facts::tick(t0(), readiness, host_stalled, alerts)
}

/// The state table: every row is one hard case of the brief.
#[test]
fn the_live_mark_follows_the_state_table() {
    let s = Duration::seconds;
    let (healthy, unknown) = (CanaryHealth::Healthy, CanaryHealth::Unknown);
    let bad = |r| CanaryHealth::NotHealthy(r);
    // (readiness, host_stalled, host alert offset from the tick in s, mark)
    let rows: [(Option<StartReadiness>, bool, Option<i64>, CanaryHealth); 14] = [
        (Some(Go), false, None, healthy),
        (Some(GoWithCaveats), false, None, healthy),
        (Some(NoGo), false, None, bad(Reason::ReadinessNoGo)),
        // The near window: 30 s before and 15 s after, ends included.
        (Some(Go), false, Some(-31), healthy),
        (Some(Go), false, Some(-30), bad(Reason::HostAlert)),
        (Some(Go), false, Some(0), bad(Reason::HostAlert)),
        (Some(Go), false, Some(15), bad(Reason::HostAlert)),
        (Some(Go), false, Some(16), healthy),
        // A host-stalled tick.
        (Some(Go), true, None, bad(Reason::HostStalled)),
        // No readiness event (an old session): unknown, not healthy and not unhealthy ...
        (None, false, None, unknown),
        // ... until another fact says the host is not healthy.
        (None, false, Some(-5), bad(Reason::HostAlert)),
        (None, true, None, bad(Reason::HostStalled)),
        // A level this version does not know is no readiness.
        (Some(StartReadiness::Other), false, None, unknown),
        // The first reason of the order wins.
        (Some(NoGo), true, Some(0), bad(Reason::ReadinessNoGo)),
    ];
    for (readiness, stalled, alert, want) in rows {
        let alerts: Vec<_> = alert.map(|o| t0() + s(o)).into_iter().collect();
        assert_eq!(live(&facts(readiness, stalled, &alerts)), want, "{readiness:?} stalled={stalled} alert={alert:?}");
    }
}

/// The report input is the live input plus Observer Trust `polluted`; the tick never reads trust.
#[test]
fn a_polluted_report_is_not_healthy_and_a_clean_one_is() {
    let f = facts(Some(Go), false, &[]);
    assert_eq!(report(&f, TrustLevel::Clean), CanaryHealth::Healthy);
    assert_eq!(report(&f, TrustLevel::Caution), CanaryHealth::Healthy, "caution is not polluted");
    assert_eq!(report(&f, TrustLevel::Polluted), CanaryHealth::NotHealthy(Reason::ObserverPolluted));
    // Polluted trust with a live GO: the live mark is healthy, the report mark is not.
    assert_eq!(live(&f), CanaryHealth::Healthy);
    // A readiness NO-GO or a host alert is named before the pollution.
    let alerts = [t0()];
    assert_eq!(report(&facts(Some(Go), false, &alerts), TrustLevel::Polluted), CanaryHealth::NotHealthy(Reason::HostAlert));
    assert_eq!(report(&facts(Some(NoGo), false, &[]), TrustLevel::Polluted), CanaryHealth::NotHealthy(Reason::ReadinessNoGo));
    // No readiness event and a clean trust: unknown.
    assert_eq!(report(&facts(None, false, &[]), TrustLevel::Clean), CanaryHealth::Unknown);
}

/// The window is the analyzer's: the constants are not copied.
#[test]
fn the_near_window_is_the_analyzers() {
    use crate::analyze::HOST_NEAR_BEFORE_S;
    let at = t0();
    assert!(host_alert_near(at - Duration::seconds(HOST_NEAR_BEFORE_S), at, at));
    assert!(!host_alert_near(at - Duration::seconds(HOST_NEAR_BEFORE_S + 1), at, at));
    assert!(host_alert_near(at + Duration::seconds(HOST_NEAR_AFTER_S), at, at));
    assert!(!host_alert_near(at + Duration::seconds(HOST_NEAR_AFTER_S + 1), at, at));
}

/// A span (an outage of the daily summary): the window runs from before its start to after its end.
#[test]
fn a_host_alert_inside_a_span_counts() {
    let end = t0() + Duration::seconds(600);
    let alerts = [t0() + Duration::seconds(300)];
    let span = Facts { until: end, ..facts(Some(Go), false, &alerts) };
    assert_eq!(report(&span, TrustLevel::Clean), CanaryHealth::NotHealthy(Reason::HostAlert));
    assert_eq!(live(&facts(Some(Go), false, &alerts)), CanaryHealth::Healthy, "a tick is not the span");
    let late = [end + Duration::seconds(HOST_NEAR_AFTER_S + 1)];
    assert_eq!(report(&Facts { until: end, ..facts(Some(Go), false, &late) }, TrustLevel::Clean), CanaryHealth::Healthy);
}

#[test]
fn a_reason_code_round_trips() {
    for r in [Reason::ReadinessNoGo, Reason::HostStalled, Reason::HostAlert, Reason::ObserverPolluted] {
        assert_eq!(Reason::from_code(r.code()), Some(r));
    }
    assert_eq!(Reason::from_code("from_a_newer_version"), None);
}

/// The mark of a whole session: the readiness and the trust, no moment.
#[test]
fn the_mark_of_a_session_reads_readiness_and_trust() {
    for (readiness, trust, want) in [
        (Some(Go), TrustLevel::Clean, CanaryHealth::Healthy),
        (Some(GoWithCaveats), TrustLevel::Caution, CanaryHealth::Healthy),
        (Some(Go), TrustLevel::Polluted, CanaryHealth::NotHealthy(Reason::ObserverPolluted)),
        (Some(NoGo), TrustLevel::Clean, CanaryHealth::NotHealthy(Reason::ReadinessNoGo)),
        (None, TrustLevel::Clean, CanaryHealth::Unknown),
        (None, TrustLevel::Polluted, CanaryHealth::NotHealthy(Reason::ObserverPolluted)),
    ] {
        assert_eq!(session(readiness, trust), want, "{readiness:?} {trust:?}");
    }
}

/// Task 0427a (ADR 0018 D2 rule 3): a not healthy canary never makes a network-caused bundle.
#[test]
fn network_caused_needs_a_layer_and_a_healthy_canary() {
    use crate::model::Verdict::{AllOk, Dns, InternetProblem, Mixed, SinglePath, WifiProblem};
    let not = CanaryHealth::NotHealthy(Reason::HostAlert);
    let rows = [
        (WifiProblem, CanaryHealth::Healthy, Some(true)),
        (InternetProblem, CanaryHealth::Healthy, Some(true)),
        (Dns, CanaryHealth::Healthy, Some(true)),
        (WifiProblem, not, Some(false)),
        (InternetProblem, CanaryHealth::NotHealthy(Reason::HostStalled), Some(false)),
        (Mixed, not, Some(false)),
        (AllOk, CanaryHealth::Healthy, Some(false)),
        (AllOk, CanaryHealth::Unknown, Some(false)),
        (WifiProblem, CanaryHealth::Unknown, None),
        (Mixed, CanaryHealth::Healthy, None),
        (SinglePath, CanaryHealth::Healthy, None),
    ];
    for (verdict, health, want) in rows {
        assert_eq!(network_caused(verdict, health), want, "{verdict:?} {health:?}");
    }
}
