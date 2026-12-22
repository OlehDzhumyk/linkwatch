//! Table tests of the pack rules. Each row changes one thing of a healthy 8 h dual-path pack.

use super::*;
use crate::compare::{CompareReport, CorrelatedIncident, CorrelatedKind, NetworkMatch, PairMatch};
use crate::model::Msg;
use crate::model::Verdict::{
    self, Dns, InternetProblem, LineProblem, Mixed, RouterProblem, SinglePath, UpstreamProblem, WifiProblem, WiredProblem,
};
use chrono::DateTime;

mod dns_causes;
mod episodes;

type Change = fn(&mut RuleFacts);
/// A name, the change, the comparison and the expected answer of a fault rule.
type FaultRow<'a> = (&'a str, Change, Option<&'a CompareReport>, bool);
/// A name, the change, the comparison, whether the pack goes to the provider, level and warnings.
type LevelRow<'a> = (&'a str, Change, Option<&'a CompareReport>, bool, Level, &'a [Warning]);
/// (case, change, for the provider, redirect and recipient, the person must choose the recipient)
type RedirectRow<'a> = (&'a str, Change, bool, Option<(Redirect, Recipient)>, bool);

fn healthy(change: Change) -> RuleFacts {
    let mut f = RuleFacts {
        has_sessions: true,
        has_wired: true,
        counted_wired: true,
        has_wifi: true,
        all_wired_healthy: true,
        dual_path: true,
        clock: ClockSync::Synced,
        max_hours: 8.0,
        ..Default::default()
    };
    change(&mut f);
    f
}

fn same(_: &mut RuleFacts) {}

/// One network incident per cause.
fn causes(of: &[Verdict]) -> LayerIncidents {
    of.iter().copied().collect()
}

/// A Wi-Fi incident whose episode came while the cable stayed up (`wifi_only_episodes`).
fn wifi_incident(f: &mut RuleFacts) {
    (f.incidents, f.wifi_only_episodes) = (causes(&[WifiProblem]), 1);
}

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
    let unconfirmed = correlated(CorrelatedKind::NotConfirmed);
    let mismatch = other_network();
    // Each guard row has a Wi-Fi-only episode (task 0388 r2 f1): it fails only on its own guard.
    let rows: [FaultRow; 16] = [
        ("a Wi-Fi incident", wifi_incident, None, true),
        // Task 0388 r1 f1: the cable failed at the time of the Wi-Fi incident (no Wi-Fi-only episode).
        ("a Wi-Fi incident while a cable failed", |f| f.incidents = causes(&[WifiProblem]), None, false),
        ("no incident", same, None, false),
        ("no counted cable", |f| (f.incidents, f.wifi_only_episodes, f.counted_wired) = (causes(&[WifiProblem]), 1, false), None, false),
        (
            "an unhealthy cable",
            |f| (f.incidents, f.wifi_only_episodes, f.all_wired_healthy) = (causes(&[WifiProblem]), 1, false),
            None,
            false,
        ),
        ("a router incident", |f| (f.incidents, f.wifi_only_episodes) = (causes(&[WifiProblem, RouterProblem]), 1), None, false),
        ("a beyond-router incident", |f| (f.incidents, f.wifi_only_episodes) = (causes(&[WifiProblem, InternetProblem]), 1), None, false),
        ("a DNS incident", |f| (f.incidents, f.wifi_only_episodes) = (causes(&[WifiProblem, Dns]), 1), None, false),
        ("a mixed incident", |f| (f.incidents, f.wifi_only_episodes) = (causes(&[WifiProblem, Mixed]), 1), None, false),
        // Task 0388 r1: a wired incident at another time does not undo a Wi-Fi-only episode.
        (
            "a wired incident at another time",
            |f| (f.incidents, f.wifi_only_episodes) = (causes(&[WifiProblem, WiredProblem]), 1),
            None,
            true,
        ),
        ("another network", wifi_incident, Some(&mismatch), false),
        ("a shared outage", wifi_incident, Some(&shared), false),
        ("Wi-Fi path failed alone", |f| f.wifi_only_episodes = 1, Some(&local), true),
        ("Wi-Fi outage, other session up", |f| f.wifi_only_episodes = 1, Some(&wifi_corr), true),
        ("only the host failed", |f| f.observer_incidents = 3, Some(&local), false),
        // Task 0222 (M15): only a polluted observer saw the outage.
        ("Wi-Fi path failed alone, not confirmed", |f| f.wifi_only_episodes = 1, Some(&unconfirmed), false),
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
        ("a network incident too", |f| (f.load_incidents, f.incidents) = (2, causes(&[SinglePath])), None, false),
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
        ("a Wi-Fi incident", |f| f.incidents = causes(&[WifiProblem]), true),
        ("a weak signal", |f| f.worst_signal_dbm = Some(-75.0), true),
        ("a usable signal", |f| f.worst_signal_dbm = Some(-74.9), false),
        ("many retries", |f| f.max_retry_per_min = Some(60.0), true),
        ("fewer retries", |f| f.max_retry_per_min = Some(59.9), false),
    ];
    for (name, change, want) in symptoms {
        assert_eq!(FaultRules::judge(&healthy(change), None).wifi_symptoms, want, "{name}");
    }
    let observers: [(f64, Change, bool); 4] = [
        (2.0, same, true),
        (1.99, same, false),
        (8.0, |f| f.clock = ClockSync::Unsynced, false),
        (8.0, |f| f.clock = ClockSync::Unknown, false),
    ];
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
    let rows: [LevelRow; 17] = [
        ("healthy", same, None, true, Level::High, &[]),
        ("6 h", |f| f.max_hours = 6.0, None, true, Level::High, &[]),
        ("under 6 h", |f| f.max_hours = 5.99, None, true, Level::Medium, &[]),
        ("2 h", |f| f.max_hours = 2.0, None, true, Level::Medium, &[]),
        ("under 2 h", |f| f.max_hours = 1.99, None, true, Level::Low, &[Warning::ShortRun { hours: 1.99 }]),
        ("no measured time", |f| f.max_hours = 0.0, None, true, Level::Low, &[]),
        ("one path", |f| f.dual_path = false, None, true, Level::Medium, &[]),
        ("two observers", |f| f.dual_path = false, Some(&together), true, Level::High, &[]),
        ("another network", same, Some(&mismatch), true, Level::Low, &[Warning::NetworkMismatch]),
        ("Wi-Fi only, to the ISP", |f| (f.counted_wired, f.dual_path) = (false, false), None, true, Level::Low, &[Warning::WifiOnlyForIsp]),
        ("Wi-Fi only, to the admin", |f| (f.counted_wired, f.dual_path) = (false, false), None, false, Level::Medium, &[]),
        ("power save", |f| f.any_power_save = true, None, true, Level::Low, &[Warning::PowerSave]),
        ("host disturbed", |f| f.any_polluted = true, None, true, Level::Low, &[Warning::ObserverPolluted]),
        ("clock not synchronised", |f| f.clock = ClockSync::Unsynced, None, true, Level::Low, &[Warning::NtpUnsynced]),
        ("clock not known", |f| f.clock = ClockSync::Unknown, None, true, Level::Medium, &[Warning::NtpUnknown]),
        (
            "clock not known, under 2 h",
            |f| (f.clock, f.max_hours) = (ClockSync::Unknown, 1.99),
            None,
            true,
            Level::Low,
            &[Warning::ShortRun { hours: 1.99 }, Warning::NtpUnknown],
        ),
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
    let rows: [RedirectRow; 9] = [
        ("healthy", same, true, None, false),
        (
            "Wi-Fi only, first",
            |f| {
                wifi_incident(f);
                (f.load_incidents, f.rogue_dhcp) = (1, true);
            },
            true,
            Some((Redirect::WifiOnly, Recipient::Landlord)),
            true,
        ),
        (
            "load only, before DHCP",
            |f| (f.load_incidents, f.rogue_dhcp) = (1, true),
            true,
            Some((Redirect::LoadOnly, Recipient::Admin)),
            true,
        ),
        ("a second DHCP server", |f| f.rogue_dhcp = true, true, Some((Redirect::RogueDhcp, Recipient::Admin)), true),
        ("only the host failed", |f| f.observer_incidents = 3, true, None, false),
        ("not to the provider", |f| f.rogue_dhcp = true, false, None, false),
        // Task 0376: a disturbed host has no redirect, but the person must choose the recipient.
        ("host disturbed, to the provider", |f| f.any_polluted = true, true, None, true),
        ("host disturbed, not to the provider", |f| f.any_polluted = true, false, None, false),
        (
            "Wi-Fi only and host disturbed",
            |f| {
                wifi_incident(f);
                f.any_polluted = true;
            },
            true,
            Some((Redirect::WifiOnly, Recipient::Landlord)),
            true,
        ),
    ];
    for (name, change, for_isp, want, choose) in rows {
        let f = healthy(change);
        let got = readiness(&f, &FaultRules::judge(&f, None), for_isp);
        assert_eq!(got.redirect.map(|r| (r, r.recipient())), want, "{name}");
        assert_eq!(got.choose_recipient, choose, "{name}: choose the recipient");
    }
}

#[test]
fn only_observed_facts_are_ruled_out() {
    use RuledOutItem::{HostContinuous, LoadExcluded, NtpSynced, ObserverExcluded, PowerSaveOff, RouterNoReboot, WiredTested};
    let all = [WiredTested, NtpSynced, PowerSaveOff, HostContinuous, ObserverExcluded(0)];
    let rows: [(&str, Change, Vec<RuledOutItem>); 11] = [
        ("healthy, no router data", same, all.to_vec()),
        ("host incidents", |f| f.observer_incidents = 3, vec![WiredTested, NtpSynced, PowerSaveOff, HostContinuous, ObserverExcluded(3)]),
        ("load incidents", |f| f.load_incidents = 2, [all.as_slice(), &[LoadExcluded(2)]].concat()),
        ("no wired path", |f| f.has_wired = false, vec![NtpSynced, PowerSaveOff, HostContinuous, ObserverExcluded(0)]),
        ("power save and gaps", |f| (f.any_power_save, f.any_gaps) = (true, true), vec![WiredTested, NtpSynced, ObserverExcluded(0)]),
        ("clock not known", |f| f.clock = ClockSync::Unknown, vec![WiredTested, PowerSaveOff, HostContinuous, ObserverExcluded(0)]),
        ("clock not synchronised", |f| f.clock = ClockSync::Unsynced, vec![WiredTested, PowerSaveOff, HostContinuous, ObserverExcluded(0)]),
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

type Peak = Option<f64>;

/// Bufferbloat starts at 150 ms and at 3 times the idle RTT, both limits included.
#[test]
fn bufferbloat_starts_at_its_limits() {
    let rows: [(Peak, Peak, bool); 7] = [
        (Some(150.0), None, true),
        (Some(149.9), None, false),
        (Some(150.0), Some(50.0), true),
        (Some(150.0), Some(50.1), false),
        (Some(300.0), Some(100.0), true),
        (Some(299.9), Some(100.0), false),
        (Some(149.9), Some(10.0), false),
    ];
    for (loaded, idle, want) in rows {
        let mut f = healthy(same);
        (f.loaded_rtt_peak_ms, f.idle_rtt_ms) = (loaded, idle);
        let due = asks(&f, &FaultRules::judge(&f, None), Audience::Isp);
        assert_eq!(due.iter().any(|a| a.kind == AskKind::Bufferbloat), want, "{loaded:?} ms, idle {idle:?}");
    }
}

/// A name, the change, the reader of the pack and the asks with their severity and reader.
type AskRow<'a> = (&'a str, Change, Audience, &'a [(AskKind, Severity, Audience)]);

#[test]
fn each_ask_follows_its_evidence_and_the_reader_of_the_pack() {
    use AskKind as K;
    use Audience::{Admin, Isp, Landlord};
    use Severity::{Critical, High, Info, Medium};
    let ap = [(K::LandlordWiredAp, High, Landlord), (K::LandlordNoRepeaters, Medium, Landlord)];
    let rows: [AskRow; 19] = [
        ("healthy", same, Isp, &[]),
        ("a second DHCP server", |f| f.rogue_dhcp = true, Isp, &[(K::RogueDhcp, Critical, Admin)]),
        ("a line incident", |f| f.incidents = causes(&[LineProblem]), Admin, &[(K::IspAccessLine, High, Isp)]),
        ("an upstream incident", |f| f.incidents = causes(&[UpstreamProblem]), Isp, &[(K::IspAccessLine, High, Isp)]),
        ("a router reset, to the ISP", |f| f.router_resets = 1, Isp, &[(K::Router, High, Isp)]),
        ("a router incident, to the landlord", |f| f.incidents = causes(&[RouterProblem]), Landlord, &[(K::Router, High, Admin)]),
        ("DNS, to the landlord", |f| f.incidents = causes(&[Dns]), Landlord, &[(K::Dns, Medium, Isp)]),
        ("DNS, to the admin", |f| f.incidents = causes(&[Dns]), Admin, &[(K::Dns, Medium, Admin)]),
        // Task 0224 s2: the router's DNS relay failed; the ask goes to the router, not to the ISP.
        ("router DNS, to the ISP", |f| (f.incidents, f.dns.router) = (causes(&[Dns]), 1), Isp, &[(K::DnsRouter, Medium, Admin)]),
        // Task 0224 s1: the provider's DNS failed while a public server answered.
        ("provider DNS, to the ISP", |f| (f.incidents, f.dns.provider) = (causes(&[Dns]), 1), Isp, &[(K::Dns, Medium, Isp)]),
        (
            "router and provider DNS",
            |f| (f.incidents, f.dns.router, f.dns.provider) = (causes(&[Dns, Dns]), 1, 1),
            Isp,
            &[(K::DnsRouter, Medium, Admin), (K::Dns, Medium, Isp)],
        ),
        ("only under load", |f| f.load_incidents = 1, Isp, &[(K::Bufferbloat, Medium, Isp)]),
        ("slow under load", |f| f.loaded_rtt_peak_ms = Some(200.0), Admin, &[(K::Bufferbloat, Info, Admin)]),
        ("evening on the cable", |f| f.evening.note("f_evening_rtt"), Admin, &[(K::EveningCongestion, Medium, Isp)]),
        ("weak signal, to the ISP", |f| f.worst_signal_dbm = Some(-80.0), Isp, &[]),
        ("weak signal, to the admin", |f| f.worst_signal_dbm = Some(-80.0), Admin, &[(K::AdminWifi, Medium, Admin)]),
        ("weak signal, to the landlord", |f| f.worst_signal_dbm = Some(-80.0), Landlord, &ap),
        ("Wi-Fi only, to the ISP", wifi_incident, Isp, &ap),
        ("a risky port", |f| f.risky_ports = true, Isp, &[(K::FirmwareHardening, Medium, Admin)]),
    ];
    for (name, change, audience, want) in rows {
        let f = healthy(change);
        let got: Vec<_> = asks(&f, &FaultRules::judge(&f, None), audience).iter().map(|a| (a.kind, a.severity, a.target)).collect();
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn only_an_open_high_or_warn_port_is_risky() {
    for (open, risk, want) in [(true, "high", true), (true, "warn", true), (true, "info", false), (false, "high", false)] {
        assert_eq!(is_risky_port(open, risk), want, "{open} {risk}");
    }
}

#[test]
fn a_slow_evening_is_of_the_household_only_with_more_devices() {
    // (finding codes, has a cable, household surge, upstream congestion)
    let rows: [(&[&str], bool, bool, bool); 6] = [
        (&["f_evening_speed"], true, false, true),
        (&["f_evening_rtt"], false, false, false),
        (&["f_evening_rtt", "f_lan_evening"], true, true, false),
        (&["f_evening_speed", "f_lan_evening"], false, true, false),
        (&["f_lan_evening"], true, false, false),
        (&["f_lan"], true, false, false),
    ];
    for (codes, wired, household, upstream) in rows {
        let mut signs = EveningSigns::default();
        codes.iter().for_each(|code| signs.note(code));
        assert_eq!((signs.household_surge(), signs.upstream_congestion(wired)), (household, upstream), "{codes:?} {wired}");
    }
}

/// The web API and `support-report --json` name these values; the UI reads the same strings.
#[test]
fn audience_and_severity_have_their_wire_names() {
    for (a, want) in [(Audience::Isp, "isp"), (Audience::Landlord, "landlord"), (Audience::Admin, "admin")] {
        assert_eq!(serde_json::to_string(&a).unwrap(), format!("\"{want}\""));
    }
    let severities = [(Severity::Critical, "critical"), (Severity::High, "high"), (Severity::Medium, "medium"), (Severity::Info, "info")];
    for (s, want) in severities {
        assert_eq!(serde_json::to_string(&s).unwrap(), format!("\"{want}\""));
    }
}
