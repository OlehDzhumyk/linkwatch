//! Task 0432: the escalation rule. One row per case of the brief (Rejects and Hard cases).

use super::*;
use chrono::TimeDelta;
use lw_model::EvidenceLevel::{Basic, Deep, Diagnose};

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-10T12:00:00Z").map(|t| t.to_utc()).unwrap_or_default()
}

/// An incident `days` before now that ends `attribution` with `blinds`.
fn inc(days: i64, attribution: Attribution, blinds: &[BlindCause]) -> PastIncident {
    PastIncident { start: now() - TimeDelta::hours(days * 24 + 1), attribution, blinds: blinds.to_vec() }
}

fn blinded(days: &[i64], by: BlindCause) -> Vec<PastIncident> {
    days.iter().map(|d| inc(*d, Attribution::Inconclusive, &[by])).collect()
}

const WIFI_ONLY: Ladder = Ladder { wifi_path: true, wired_path: false, level: Basic };
const BOTH: Ladder = Ladder { wifi_path: true, wired_path: true, level: Basic };
const WIRED_ONLY: Ladder = Ladder { wifi_path: false, wired_path: true, level: Basic };

fn with(l: Ladder, level: EvidenceLevel) -> Ladder {
    Ladder { level, ..l }
}

/// [case, incidents, ladder, accepted, the step (None: no item)]
type Row = (&'static str, Vec<PastIncident>, Ladder, &'static [&'static str], Option<Step>);

#[test]
fn the_cases_of_the_brief() {
    use BlindCause::{BusyChannel, ClockUnsynced, GatewaySilent, IspHopUnknown, MonitorGap, ObserverPolluted, WeakSignal};
    let three_busy = blinded(&[1, 2, 3], BusyChannel);
    let mixed = vec![
        inc(1, Attribution::Inconclusive, &[BusyChannel]),
        inc(2, Attribution::Inconclusive, &[WeakSignal]),
        inc(3, Attribution::Inconclusive, &[ClockUnsynced]),
    ];
    let one_old = blinded(&[1, 2, 8], BusyChannel);
    let network = vec![
        inc(1, Attribution::Network, &[BusyChannel]),
        inc(2, Attribution::Network, &[BusyChannel]),
        inc(3, Attribution::Network, &[BusyChannel]),
    ];
    let rows: [Row; 17] = [
        ("reject 1: 3 in 7 days, same blind, cable path present", three_busy.clone(), BOTH, &[], Some(Step::Diagnose)),
        ("reject 1: 2 incidents give none", blinded(&[1, 2], BusyChannel), BOTH, &[], None),
        (
            "reject 1: an accepted code gives none (deep accepted too)",
            three_busy.clone(),
            BOTH,
            &["escalate_diagnose", "escalate_deep"],
            None,
        ),
        ("invariant: free physical step first (no cable path)", three_busy.clone(), WIFI_ONLY, &[], Some(Step::CablePath)),
        ("physical step accepted: next is diagnose", three_busy.clone(), WIFI_ONLY, &["no_wired_path"], Some(Step::Diagnose)),
        ("hard: 3 incidents with 3 different blinds", mixed, BOTH, &[], None),
        ("hard: 3 incidents, 1 older than 7 days", one_old, BOTH, &[], None),
        ("hard: a blind that no step removes", blinded(&[1, 2, 3], ClockUnsynced), BOTH, &[], None),
        ("hard: monitor gaps: no step removes them", blinded(&[1, 2, 3], MonitorGap), WIFI_ONLY, &[], None),
        ("a silent router: no step makes it answer (synthetic data)", blinded(&[1, 2, 3], GatewaySilent), WIFI_ONLY, &[], None),
        ("hard: accepted escalate_diagnose while escalate_deep is due", three_busy.clone(), BOTH, &["escalate_diagnose"], Some(Step::Deep)),
        ("hard: a session with no incidents", Vec::new(), BOTH, &[], None),
        // Synthetic data: the analyzer makes no `inconclusive` incident with these blinds today (docs/ADVISOR.md).
        ("hard: Ethernet only: no Wi-Fi step", blinded(&[1, 2, 3], IspHopUnknown), WIRED_ONLY, &[], Some(Step::Deep)),
        (
            "Ethernet only: a polluted observer asks for diagnose (synthetic data)",
            blinded(&[1, 2, 3], ObserverPolluted),
            WIRED_ONLY,
            &[],
            Some(Step::Diagnose),
        ),
        ("network-caused incidents are not blinded", network, BOTH, &[], None),
        ("diagnose in force: deep next", three_busy.clone(), with(BOTH, Diagnose), &[], Some(Step::Deep)),
        ("deep in force: a second point or the pack", three_busy, with(BOTH, Deep), &[], Some(Step::SendPack)),
    ];
    for (case, incidents, ladder, accepted, want) in rows {
        let accepted: Vec<String> = accepted.iter().map(|s| s.to_string()).collect();
        let got = escalate(&incidents, &ladder, &accepted, now());
        assert_eq!(got.as_ref().map(|e| e.step), want, "{case}: {got:?}");
    }
}

/// The item shows its evidence: the blind and each counted incident, oldest first; one incident
/// that two index entries name counts once.
#[test]
fn the_evidence_is_the_blind_and_the_incidents() {
    let mut incidents = blinded(&[3, 1, 2], BlindCause::WeakSignal);
    incidents.push(incidents[0].clone());
    let e = escalate(&incidents, &BOTH, &[], now()).expect("three incidents");
    assert_eq!(e.blind, BlindCause::WeakSignal);
    let days: Vec<i64> = e.incidents.iter().map(|t| (now() - *t).num_days()).collect();
    assert_eq!(days, [3, 2, 1]);
    assert_eq!(e.step.code(), "escalate_diagnose");
}

/// Two blinds over the limit: the one with more incidents wins; on a tie, the lower step.
#[test]
fn one_suggestion_when_two_blinds_count() {
    let mut incidents = blinded(&[1, 2, 3], BlindCause::IspHopUnknown);
    incidents.extend(blinded(&[1, 2, 3, 4], BlindCause::ObserverPolluted));
    let e = escalate(&incidents, &WIRED_ONLY, &[], now()).expect("a step");
    assert_eq!((e.blind, e.step, e.incidents.len()), (BlindCause::ObserverPolluted, Step::Diagnose, 4));
    let tie = [blinded(&[1, 2, 3], BlindCause::IspHopUnknown), blinded(&[1, 2, 3], BlindCause::ObserverPolluted)].concat();
    assert_eq!(escalate(&tie, &WIRED_ONLY, &[], now()).map(|e| e.step), Some(Step::Diagnose));
}

/// The ladder order holds for every blind: physical steps before `diagnose`, `diagnose` before `deep`.
#[test]
fn every_ladder_is_in_order_and_names_no_new_physical_code() {
    use BlindCause::*;
    for b in [
        BusyChannel,
        WeakSignal,
        ClockUnsynced,
        PowerSave,
        Vpn,
        MonitorGap,
        ObserverPolluted,
        SelfTraffic,
        OwnSpeedTests,
        IspHopUnknown,
        GatewaySilent,
    ] {
        let steps = removed_by(b);
        assert!(steps.windows(2).all(|w| w[0] < w[1]), "{b:?}: {steps:?}");
        assert!(!steps.contains(&Step::SendPack), "{b:?}: the pack follows deep, it removes no blind");
    }
    assert_eq!(removed_by(BusyChannel), [Step::CablePath, Step::Diagnose, Step::Deep]);
    assert_eq!(removed_by(PowerSave), [Step::PowerSaveOff]);
    assert!(removed_by(ClockUnsynced).is_empty() && removed_by(MonitorGap).is_empty());
}
