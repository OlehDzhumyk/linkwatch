//! Table tests of the pack rules. Each row changes one thing of a healthy 8 h dual-path pack.

use super::*;
use crate::compare::{CompareReport, CorrelatedIncident, CorrelatedKind, NetworkMatch, PairMatch};
use crate::model::Msg;
use chrono::DateTime;

type Change = fn(&mut RuleFacts);
/// A name, the change, the comparison and the expected answer of a fault rule.
type FaultRow<'a> = (&'a str, Change, Option<&'a CompareReport>, bool);
/// A name, the change, the comparison, whether the pack goes to the provider, level and warnings.
type LevelRow<'a> = (&'a str, Change, Option<&'a CompareReport>, bool, Level, &'a [Warning]);
type RedirectRow<'a> = (&'a str, Change, bool, Option<(Redirect, Recipient)>);

fn healthy(change: Change) -> RuleFacts {
    let mut f = RuleFacts {
        has_sessions: true,
        has_wired: true,
        has_wifi: true,
        all_wired_healthy: true,
        dual_path: true,
        all_ntp_synced: true,
        max_hours: 8.0,
        ..Default::default()
    };
    change(&mut f);
    f
}

fn same(_: &mut RuleFacts) {}

fn correlated(kind: CorrelatedKind) -> CompareReport {
    let t = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let incident = CorrelatedIncident { start: t, end: t, kind, detail: String::new(), affected: vec![], unaffected: vec![] };
    CompareReport { correlated: vec![incident], ..Default::default() }
}

fn other_network() -> CompareReport {
    let pair = PairMatch {
        a: "a".into(),
        b: "b".into(),
        match_kind: NetworkMatch::Different,
        reason: String::new(),
        reason_msg: Msg { code: String::new(), text: String::new(), args: Default::default() },
    };
    CompareReport { network_matches: vec![pair], ..Default::default() }
}

fn overlap(hours: f64) -> CompareReport {
    CompareReport { overlap_hours: hours, ..Default::default() }
}

#[test]
fn only_a_wifi_failure_with_a_healthy_cable_is_a_wifi_only_fault() {
    let shared = correlated(CorrelatedKind::SharedOutage);
    let local = correlated(CorrelatedKind::LocalOnly);
    let wifi_corr = correlated(CorrelatedKind::WifiOnlyOutage);
    let mismatch = other_network();
    let rows: [FaultRow; 13] = [
        ("a Wi-Fi incident", |f| f.wifi_incidents = 1, None, true),
        ("no incident", same, None, false),
        ("no wired path", |f| (f.wifi_incidents, f.has_wired) = (1, false), None, false),
        ("an unhealthy cable", |f| (f.wifi_incidents, f.all_wired_healthy) = (1, false), None, false),
        ("a router incident", |f| (f.wifi_incidents, f.router_incidents) = (1, 1), None, false),
        ("a beyond-router incident", |f| (f.wifi_incidents, f.beyond_router_incidents) = (1, 1), None, false),
        ("a DNS incident", |f| (f.wifi_incidents, f.dns_incidents) = (1, 1), None, false),
        ("a mixed incident", |f| (f.wifi_incidents, f.mixed_incidents) = (1, 1), None, false),
        ("another network", |f| f.wifi_incidents = 1, Some(&mismatch), false),
        ("a shared outage", |f| f.wifi_incidents = 1, Some(&shared), false),
        ("Wi-Fi path failed alone", |f| f.wifi_path_incidents = 1, Some(&local), true),
        ("Wi-Fi outage, other session up", |f| f.wifi_path_incidents = 1, Some(&wifi_corr), true),
        ("only the host failed", |f| f.observer_incidents = 3, Some(&local), false),
    ];
    for (name, change, cmp, want) in rows {
        assert_eq!(FaultRules::judge(&healthy(change), cmp).wifi_only_fault, want, "{name}");
    }
}

#[test]
fn outages_only_under_load_are_a_load_only_fault() {
    let shared = correlated(CorrelatedKind::SharedOutage);
    let rows: [FaultRow; 5] = [
        ("load incidents only", |f| f.load_incidents = 2, None, true),
        ("a network incident too", |f| (f.load_incidents, f.network_incidents) = (2, 1), None, false),
        ("no incident", same, None, false),
        ("a shared outage", |f| f.load_incidents = 2, Some(&shared), false),
        ("only the host failed", |f| f.observer_incidents = 3, None, false),
    ];
    for (name, change, cmp, want) in rows {
        assert_eq!(FaultRules::judge(&healthy(change), cmp).load_only_fault, want, "{name}");
    }
}

#[test]
fn the_other_fault_rules_hold_at_their_limits() {
    let symptoms: [(&str, Change, bool); 6] = [
        ("none", same, false),
        ("a Wi-Fi incident", |f| f.wifi_incidents = 1, true),
        ("a weak signal", |f| f.worst_signal_dbm = Some(-75.0), true),
        ("a usable signal", |f| f.worst_signal_dbm = Some(-74.9), false),
        ("many retries", |f| f.max_retry_per_min = Some(60.0), true),
        ("fewer retries", |f| f.max_retry_per_min = Some(59.9), false),
    ];
    for (name, change, want) in symptoms {
        assert_eq!(FaultRules::judge(&healthy(change), None).wifi_symptoms, want, "{name}");
    }
    let observers: [(f64, Change, bool); 3] = [(2.0, same, true), (1.99, same, false), (8.0, |f| f.all_ntp_synced = false, false)];
    for (hours, change, want) in observers {
        assert_eq!(FaultRules::judge(&healthy(change), Some(&overlap(hours))).concurrent_observers, want, "{hours} h");
    }
    for (pct, want) in [(99.5, true), (99.49, false)] {
        assert_eq!(is_healthy_wired(pct), want, "{pct} %");
    }
}

#[test]
fn the_readiness_level_follows_the_hours_the_paths_and_the_doubts() {
    let mismatch = other_network();
    let together = overlap(2.0);
    let rows: [LevelRow; 15] = [
        ("healthy", same, None, true, Level::High, &[]),
        ("6 h", |f| f.max_hours = 6.0, None, true, Level::High, &[]),
        ("under 6 h", |f| f.max_hours = 5.99, None, true, Level::Medium, &[]),
        ("2 h", |f| f.max_hours = 2.0, None, true, Level::Medium, &[]),
        ("under 2 h", |f| f.max_hours = 1.99, None, true, Level::Low, &[Warning::ShortRun { hours: 1.99 }]),
        ("no measured time", |f| f.max_hours = 0.0, None, true, Level::Low, &[]),
        ("one path", |f| f.dual_path = false, None, true, Level::Medium, &[]),
        ("two observers", |f| f.dual_path = false, Some(&together), true, Level::High, &[]),
        ("another network", same, Some(&mismatch), true, Level::Low, &[Warning::NetworkMismatch]),
        ("Wi-Fi only, to the ISP", |f| (f.has_wired, f.dual_path) = (false, false), None, true, Level::Low, &[Warning::WifiOnlyForIsp]),
        ("Wi-Fi only, to the admin", |f| (f.has_wired, f.dual_path) = (false, false), None, false, Level::Medium, &[]),
        ("power save", |f| f.any_power_save = true, None, true, Level::Low, &[Warning::PowerSave]),
        ("host disturbed", |f| f.any_polluted = true, None, true, Level::Low, &[Warning::ObserverPolluted]),
        ("clock", |f| f.all_ntp_synced = false, None, true, Level::Low, &[Warning::NtpUnsynced]),
        ("gaps", |f| f.any_gaps = true, None, true, Level::Low, &[Warning::MonitorGaps]),
    ];
    for (name, change, cmp, for_isp, level, warnings) in rows {
        let f = healthy(change);
        let got = readiness(&f, &FaultRules::judge(&f, cmp), for_isp);
        assert_eq!((got.level, got.warnings.as_slice()), (level, warnings), "{name}");
    }
    let empty = RuleFacts::default();
    let got = readiness(&empty, &FaultRules::judge(&empty, None), false);
    assert_eq!((got.level, got.warnings.as_slice()), (Level::Low, [Warning::NoSessions].as_slice()), "no sessions");
}

#[test]
fn a_local_fault_redirects_the_ticket_of_the_provider() {
    let rows: [RedirectRow; 6] = [
        ("healthy", same, true, None),
        (
            "Wi-Fi only, first",
            |f| (f.wifi_incidents, f.load_incidents, f.rogue_dhcp) = (1, 1, true),
            true,
            Some((Redirect::WifiOnly, Recipient::Landlord)),
        ),
        ("load only, before DHCP", |f| (f.load_incidents, f.rogue_dhcp) = (1, true), true, Some((Redirect::LoadOnly, Recipient::Admin))),
        ("a second DHCP server", |f| f.rogue_dhcp = true, true, Some((Redirect::RogueDhcp, Recipient::Admin))),
        ("only the host failed", |f| f.observer_incidents = 3, true, None),
        ("not to the provider", |f| f.rogue_dhcp = true, false, None),
    ];
    for (name, change, for_isp, want) in rows {
        let f = healthy(change);
        let got = readiness(&f, &FaultRules::judge(&f, None), for_isp).redirect;
        assert_eq!(got.map(|r| (r, r.recipient())), want, "{name}");
    }
}

#[test]
fn only_observed_facts_are_ruled_out() {
    use RuledOutItem::{HostContinuous, LoadExcluded, NtpSynced, ObserverExcluded, PowerSaveOff, RouterNoReboot, WiredTested};
    let all = [WiredTested, NtpSynced, PowerSaveOff, HostContinuous, ObserverExcluded(0)];
    let rows: [(&str, Change, Vec<RuledOutItem>); 10] = [
        ("healthy, no router data", same, all.to_vec()),
        ("host incidents", |f| f.observer_incidents = 3, vec![WiredTested, NtpSynced, PowerSaveOff, HostContinuous, ObserverExcluded(3)]),
        ("load incidents", |f| f.load_incidents = 2, [all.as_slice(), &[LoadExcluded(2)]].concat()),
        ("no wired path", |f| f.has_wired = false, vec![NtpSynced, PowerSaveOff, HostContinuous, ObserverExcluded(0)]),
        ("power save and gaps", |f| (f.any_power_save, f.any_gaps) = (true, true), vec![WiredTested, NtpSynced, ObserverExcluded(0)]),
        ("clock", |f| f.all_ntp_synced = false, vec![WiredTested, PowerSaveOff, HostContinuous, ObserverExcluded(0)]),
        (
            "router samples",
            |f| f.has_router_telemetry = true,
            vec![WiredTested, NtpSynced, PowerSaveOff, RouterNoReboot, HostContinuous, ObserverExcluded(0)],
        ),
        (
            "audit uptime 1 h",
            |f| f.router_audit_uptime_s = Some(3600),
            vec![WiredTested, NtpSynced, PowerSaveOff, RouterNoReboot, HostContinuous, ObserverExcluded(0)],
        ),
        ("audit uptime under 1 h", |f| f.router_audit_uptime_s = Some(3599), all.to_vec()),
        ("a router reset", |f| (f.has_router_telemetry, f.router_resets) = (true, 1), all.to_vec()),
    ];
    for (name, change, want) in rows {
        assert_eq!(ruled_out(&healthy(change)).items, want, "{name}");
    }
    assert_eq!(ruled_out(&RuleFacts::default()).items, [], "no sessions");
}
