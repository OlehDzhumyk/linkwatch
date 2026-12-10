//! Headline tests: every message code, the live override and the selection of the dominant
//! cause. The English texts are part of the web API, so they are compared in full.

use super::*;
use crate::analyze::attribution::Attribution;
use crate::analyze::{Episode, IfaceReport};
use crate::model::{IncidentOrigin, PathState};
use chrono::{DateTime, Duration, Utc};

mod dns_cause;
mod live_dhcp;
mod live_host_stall;
mod nothing_measured;
mod printed_dbm;

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

fn ep(cause: Verdict, secs: i64, origin: IncidentOrigin, speedtest: bool) -> Episode {
    Episode {
        iface: "eth0".into(),
        role: IfaceRole::Ethernet,
        start: t0(),
        end: t0() + Duration::seconds(secs),
        duration_s: secs as f64,
        ticks: secs as u32,
        state: PathState::IspDown,
        onset_state: PathState::IspDown,
        cause,
        origin,
        band: None,
        speedtest_active: speedtest,
        context: vec![],
        context_msg: vec![],
        finding: crate::analyze::attribution::Finding::network(),
        one_path: false,
    }
}

fn net_ep(cause: Verdict, secs: i64) -> Episode {
    ep(cause, secs, IncidentOrigin::Network, false)
}

fn iface(role: IfaceRole, signal_med: Option<f64>) -> IfaceReport {
    IfaceReport { iface: format!("{role:?}"), role: Some(role), signal_med, ..Default::default() }
}

fn report(ifaces: Vec<IfaceReport>, episodes: Vec<Episode>, net: u32, obs: u32) -> Report {
    Report { ifaces, episodes, network_incidents: net, observer_incidents: obs, ..Default::default() }
}

/// A live verdict in which two or more paths take part.
fn live(verdict: Verdict) -> Option<LiveVerdict> {
    Some(LiveVerdict::new(verdict, false))
}

/// A live verdict in which exactly one path takes part (`LiveVerdict::one_path`).
fn live_one(verdict: Verdict) -> Option<LiveVerdict> {
    Some(LiveVerdict::new(verdict, true))
}

fn check(h: &Headline, code: &str, args: &[(&str, &str)], text: &str) {
    assert_eq!(h.code, code);
    let want: BTreeMap<String, String> = args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    assert_eq!(h.args, want, "args of {code}");
    assert_eq!(h.text, text, "text of {code}");
}

#[test]
fn all_ok_observer() {
    let r = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)], vec![], 0, 2);
    let h = headline(&r, live(Verdict::AllOk));
    assert_eq!(h.verdict, Some(Verdict::AllOk));
    check(&h, "all_ok_observer", &[("n", "2")], "Network stayed healthy (2 observer-host incident(s) excluded).");
}

#[test]
fn all_ok_earlier() {
    let r = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)], vec![], 3, 1);
    let h = headline(&r, live(Verdict::AllOk));
    check(&h, "all_ok_earlier", &[("n", "3")], "Paths are healthy right now; 3 earlier incident(s) recorded in this session.");
}

#[test]
fn all_ok_recorded_without_a_live_verdict_does_not_say_right_now() {
    // No live verdict and no episode names a layer: the report cannot say how the paths are now.
    let r = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)], vec![], 3, 1);
    let h = headline(&r, None);
    assert_eq!(h.verdict, Some(Verdict::AllOk));
    check(&h, "all_ok_recorded", &[("n", "3")], "3 incident(s) recorded in this session; no single failing layer stands out.");
    assert!(!h.text.contains("right now"));
    // A live verdict makes the same report say "right now".
    check(
        &basis(&r).headline(live(Verdict::AllOk)),
        "all_ok_earlier",
        &[("n", "3")],
        "Paths are healthy right now; 3 earlier incident(s) recorded in this session.",
    );
}

fn inconclusive_report(ifaces: Vec<IfaceReport>, n: u32) -> Report {
    Report { ifaces, inconclusive_incidents: n, ..Default::default() }
}

#[test]
fn inconclusive_when_the_only_incidents_could_not_be_attributed() {
    let text = "2 incident(s) could not be attributed — see the limits listed in the report.";
    let two = || vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)];
    // Without a live verdict, with a live healthy verdict, and on a single path.
    check(&headline(&inconclusive_report(two(), 2), None), "inconclusive", &[("n", "2")], text);
    check(&headline(&inconclusive_report(two(), 2), live(Verdict::AllOk)), "inconclusive", &[("n", "2")], text);
    check(&headline(&inconclusive_report(vec![iface(IfaceRole::Wifi, None)], 2), None), "inconclusive", &[("n", "2")], text);
    // It wins over the notes about excluded observer and load incidents.
    let mut r = inconclusive_report(two(), 2);
    r.observer_incidents = 1;
    r.load_incidents = 1;
    assert_eq!(headline(&r, None).code, "inconclusive");
}

#[test]
fn network_incidents_and_a_live_layer_verdict_win_over_inconclusive() {
    let mut r = inconclusive_report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)], 2);
    r.network_incidents = 1;
    assert_eq!(headline(&r, live(Verdict::AllOk)).code, "all_ok_earlier");
    r.episodes = vec![net_ep(Verdict::LineProblem, 30)];
    assert_eq!(headline(&r, None).code, "line");
    assert_eq!(headline(&r, live(Verdict::Dns)).code, "dns");
}

fn degraded_msg(iface: &str, pct: &str) -> crate::model::Msg {
    crate::msg!("f_degraded", "{iface}: degraded for {pct}% of the time", iface = iface, pct = pct)
}

#[test]
fn degraded_when_the_finding_fired_and_there_are_no_network_incidents() {
    let two = || vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)];
    let mut r = Report { ifaces: two(), ..Default::default() };
    r.findings_msg = vec![degraded_msg("wlo1", "12"), degraded_msg("eth0", "31")];
    let text = "No outages, but eth0 had loss or delay for 31% of the time.";
    check(&headline(&r, None), "degraded", &[("iface", "eth0"), ("pct", "31")], text);
    check(&headline(&r, live(Verdict::AllOk)), "degraded", &[("iface", "eth0"), ("pct", "31")], text);
    // A single path says it too, instead of "monitoring cleanly".
    let mut one = Report { ifaces: vec![iface(IfaceRole::Wifi, None)], ..Default::default() };
    one.findings_msg = vec![degraded_msg("wlo1", "12")];
    check(
        &headline(&one, None),
        "degraded",
        &[("iface", "wlo1"), ("pct", "12")],
        "No outages, but wlo1 had loss or delay for 12% of the time.",
    );
    // Inconclusive incidents come first; network incidents and a layer verdict win over both.
    r.inconclusive_incidents = 1;
    assert_eq!(headline(&r, None).code, "inconclusive");
    r.inconclusive_incidents = 0;
    r.network_incidents = 1;
    assert_eq!(headline(&r, live(Verdict::AllOk)).code, "all_ok_earlier");
    assert_eq!(headline(&r, live(Verdict::LineProblem)).code, "line");
}

#[test]
fn all_ok_load() {
    // Drops only during our own speed test: the network is fine, but "no drops" would be false.
    let mut r = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)], vec![], 0, 0);
    r.load_incidents = 2;
    let h = headline(&r, None);
    check(&h, "all_ok_load", &[("n", "2")], "Network stayed healthy (2 drop(s) during our own speed test excluded).");
}

#[test]
fn all_ok_clean() {
    let r = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)], vec![], 0, 0);
    let h = headline(&r, None);
    assert_eq!(h.verdict, Some(Verdict::AllOk), "two interfaces and no cause fall back to AllOk");
    check(&h, "all_ok_clean", &[], "All monitored paths are healthy with no drops recorded.");
}

#[test]
fn evidence_outside_the_incidents_sets_or_guards_the_headline() {
    use crate::analyze::RouterReport;
    let ifaces = || vec![iface(IfaceRole::Wifi, None), iface(IfaceRole::Ethernet, None)];
    let resets = Some(RouterReport { samples: 100, uptime_resets: 3, ..Default::default() });
    // A changed DHCP server outranks a line outage; a changed gateway IP is no DHCP evidence.
    let line = || report(ifaces(), vec![net_ep(Verdict::LineProblem, 30)], 1, 0);
    let mut r = line();
    r.last_dhcp_server_change = DateTime::from_timestamp(1_800_000_000, 0);
    assert_eq!(headline(&r, None).code, "dhcp_server_changed");
    // A gateway change line alone (no DHCP change time, stage `context`) is no DHCP evidence.
    let mut r = line();
    r.security_events.push("01-01 12:00:00 [high] rogue_gateway (eth0): default gateway changed from 192.0.2.1 to 192.0.2.9".into());
    assert_eq!(headline(&r, None).code, "line");
    // Router resets replace "clean", but never a layer that an incident names.
    let mut r = report(ifaces(), vec![], 0, 0);
    r.router = resets.clone();
    let text = "Router telemetry shows WAN or uptime resets during the session; no single outage names the router.";
    check(&headline(&r, None), "router_resets", &[("n", "3")], text);
    let mut r = report(ifaces(), vec![net_ep(Verdict::LineProblem, 30)], 1, 0);
    r.router = resets;
    assert_eq!(headline(&r, None).code, "line");
    // Telemetry without samples is no evidence.
    let mut r = report(ifaces(), vec![], 0, 0);
    r.router = Some(RouterReport { samples: 0, uptime_resets: 3, ..Default::default() });
    assert_eq!(headline(&r, None).code, "all_ok_clean");
}

#[test]
fn a_single_path_names_speed_test_drops_and_a_held_cable_makes_its_failures_wifi() {
    // Only load-provoked drops on one path: never "clean".
    let mut r = report(vec![iface(IfaceRole::Ethernet, None)], vec![ep(Verdict::SinglePath, 6, IncidentOrigin::Network, true)], 0, 0);
    r.load_incidents = 1;
    assert_eq!(headline(&r, None).code, "single_load");
    // Single-path failures with a cable that stayed up elsewhere (support pack evidence).
    let r = report(vec![iface(IfaceRole::Wifi, Some(-60.0))], vec![net_ep(Verdict::SinglePath, 20)], 1, 0);
    let mut b = basis(&r);
    assert_eq!(b.headline(None).verdict, Some(Verdict::SinglePath));
    b.counts.evidence.wifi_only = true;
    let h = b.headline(None);
    assert_eq!((h.verdict, h.code), (Some(Verdict::WifiProblem), "wifi"));
}

#[test]
fn wifi_weak_at_or_below_minus_75_dbm() {
    for (sig, dbm) in [(-80.4, "-80"), (-75.0, "-75")] {
        let r =
            report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, Some(sig))], vec![net_ep(Verdict::WifiProblem, 20)], 1, 0);
        let h = headline(&r, None);
        assert_eq!(h.verdict, Some(Verdict::WifiProblem));
        let text = format!("Ethernet stayed stable while Wi-Fi failed — weak Wi-Fi signal (median {dbm} dBm).");
        check(&h, "wifi_weak", &[("dbm", dbm)], &text);
    }
}

#[test]
fn wifi_with_good_or_unknown_signal() {
    let text = "Ethernet stayed stable while Wi-Fi failed — issue is on the wireless hop.";
    for sig in [Some(-60.0), None, Some(-74.0)] {
        let r = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, sig)], vec![net_ep(Verdict::WifiProblem, 20)], 1, 0);
        check(&headline(&r, None), "wifi", &[], text);
    }
}

/// The attribution (Wi-Fi cause or network blame) and the headline read the same signal the
/// same way, also at exactly the limit (task 0293: at -75 dBm the attribution said weak and the
/// headline did not).
#[test]
fn attribution_and_headline_agree_on_a_weak_signal_at_the_limit() {
    use crate::analyze::attribution::{IncidentFacts, NetworkCause, attribute};
    for (sig, weak) in [(-75.0, true), (-74.0, false), (-76.0, true)] {
        let mut f = IncidentFacts::new(IfaceRole::Wifi, 20);
        f.comparable_paths = 1;
        f.signal_dbm = Some(sig);
        let attributed_weak = attribute(&f).network_causes.contains(&NetworkCause::WeakSignal);
        let r =
            report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, Some(sig))], vec![net_ep(Verdict::WifiProblem, 20)], 1, 0);
        let headline_weak = headline(&r, None).code == "wifi_weak";
        assert_eq!((attributed_weak, headline_weak), (weak, weak), "signal {sig} dBm");
    }
}

#[test]
fn wifi_signal_comes_from_the_first_wifi_interface() {
    let r = report(vec![iface(IfaceRole::Ethernet, Some(-90.0)), iface(IfaceRole::Wifi, Some(-50.0))], vec![], 1, 0);
    check(
        &headline(&r, live(Verdict::WifiProblem)),
        "wifi",
        &[],
        "Ethernet stayed stable while Wi-Fi failed — issue is on the wireless hop.",
    );
}

#[test]
fn layer_causes_name_their_code() {
    let cases = [
        (Verdict::WiredProblem, "wired", "Wi-Fi stayed up while the wired path failed — check Ethernet cable or port."),
        (
            Verdict::RouterProblem,
            "router",
            "All monitored paths failed at the router — router rebooted, stalled, or LAN stopped responding.",
        ),
        (Verdict::LineProblem, "line", "All paths reached the router but failed at the ISP hop — issue is on the access line."),
        (Verdict::InternetProblem, "internet", "Local network and ISP hop answered, but external internet targets timed out."),
        (
            Verdict::UpstreamProblem,
            "upstream",
            "All paths reached the router but failed beyond it — the ISP hop was not seen, so the line and the internet cannot be told apart.",
        ),
        (Verdict::Dns, "dns", "IP probes succeeded, but DNS name resolution failed."),
    ];
    for (cause, code, text) in cases {
        let r = report(vec![iface(IfaceRole::Ethernet, None)], vec![net_ep(cause, 30)], 1, 0);
        let h = headline(&r, None);
        assert_eq!(h.verdict, Some(cause));
        check(&h, code, &[], text);
    }
}

#[test]
fn single_path_clean() {
    let r = report(vec![iface(IfaceRole::Ethernet, None)], vec![], 0, 0);
    let h = headline(&r, None);
    assert_eq!(h.verdict, Some(Verdict::SinglePath));
    check(&h, "single_clean", &[], "Monitoring a single path cleanly (connect Ethernet alongside Wi-Fi to isolate Wi-Fi vs ISP faults).");
    // Task 0420: a live single path that fails now, with no network incident in the report, is
    // never "clean"; the same words with no report facts at all (the alert).
    let failing = "The one measured path is failing now; with one path the failing layer cannot be named. Add a second path to tell Wi-Fi from the line.";
    let now = live_one(Verdict::SinglePath);
    check(&headline(&r, now), "single_failing", &[], failing);
    check(&Basis { layer: None, counts: Counts::default() }.headline(now), "single_failing", &[], failing);
    // With network incidents the health of the path says more (task 0249).
    let with_net = report(vec![measured("eth0", IfaceRole::Ethernet, 100, 99.0, 5.0)], vec![net_ep(Verdict::SinglePath, 5)], 1, 0);
    assert_ne!(headline(&with_net, now).code, "single_failing");
}

/// Task 0294: a clean or load-only single path advises by the role of that path. Only a Wi-Fi
/// path (or one of unknown role) gets "connect Ethernet"; an Ethernet or other path gets "add a
/// second path". The code stays the same, so `CODES` does not change.
#[test]
fn a_clean_single_path_advises_by_its_role() {
    let wifi_advice = "connect Ethernet alongside Wi-Fi to isolate Wi-Fi vs ISP faults";
    let second_advice = "add a second path to tell a fault of this path from the line";
    let unknown = IfaceReport { role: None, ..measured("usb0", IfaceRole::Other, 3600, 100.0, 0.0) };
    let cases = [
        (measured("eth0", IfaceRole::Ethernet, 3600, 100.0, 0.0), "second_path", second_advice),
        (measured("usb0", IfaceRole::Other, 3600, 100.0, 0.0), "second_path", second_advice),
        (measured("wlo1", IfaceRole::Wifi, 3600, 100.0, 0.0), "cable", wifi_advice),
        (unknown, "cable", wifi_advice),
    ];
    for (path, advice, words) in cases {
        let name = path.iface.clone();
        let mut r = report(vec![path], vec![], 0, 0);
        let clean = headline(&r, None);
        check(&clean, "single_clean", &[("advice", advice)], &format!("Monitoring a single path cleanly ({words})."));
        r.load_incidents = 2;
        let load = headline(&r, None);
        let text = format!("Monitoring a single path: no drops except 2 during our own speed test ({words}).");
        check(&load, "single_load", &[("advice", advice), ("n", "2")], &text);
        for h in [&clean, &load] {
            let en = h.text.to_lowercase();
            let uk = text::localized(text::Lang::Uk, h);
            let cable = en.contains("cable") || en.contains("ethernet") || uk.contains("кабель");
            assert_eq!(cable, advice == "cable", "{name}: {en} / {uk}");
            assert!(advice == "cable" || uk.contains("Додайте другий шлях"), "{name}: {uk}");
        }
    }
    // Two configured paths, one without link: no single-path sentence at all.
    let two = report(vec![measured("eth0", IfaceRole::Ethernet, 3600, 100.0, 0.0), never_link("wlo1", IfaceRole::Wifi)], vec![], 0, 0);
    assert_eq!(headline(&two, None).code, "all_ok_clean");
}

/// A measured path: `ticks` probes, `pct` availability, `longest` seconds of the longest outage.
fn measured(name: &str, role: IfaceRole, ticks: u64, pct: f64, longest: f64) -> IfaceReport {
    IfaceReport {
        iface: name.into(),
        role: Some(role),
        ticks,
        availability_pct: pct,
        longest_s: longest,
        had_link: true,
        ..Default::default()
    }
}

/// A configured path that never had link (the `f_never_link` finding).
fn never_link(name: &str, role: IfaceRole) -> IfaceReport {
    IfaceReport { iface: name.into(), role: Some(role), ..Default::default() }
}

/// Interfaces, code, args besides the health args, advice.
type SingleCase = (Vec<IfaceReport>, &'static str, Vec<(&'static str, &'static str)>, &'static str);

/// One network-caused 1 s episode on `iface`: the longest network-caused outage of the path.
fn one_second_on(iface: &str) -> Vec<Episode> {
    vec![Episode { iface: iface.into(), ..net_ep(Verdict::SinglePath, 1) }]
}

#[test]
fn single_path_with_incidents_gives_health_and_the_right_advice() {
    let wifi = || measured("wlo1", IfaceRole::Wifi, 86_400, 99.991_898, 1.0);
    let eth = || measured("eth0", IfaceRole::Ethernet, 86_400, 99.991_898, 1.0);
    let cases: Vec<SingleCase> = vec![
        // No second interface: keep the "add a second path" advice.
        (vec![wifi()], "single_health", vec![], "Add a second path to separate Wi-Fi from the line."),
        // A cable path is configured but never had link: tell the user to connect it.
        (
            vec![wifi(), never_link("eth0", IfaceRole::Ethernet)],
            "single_health_no_link",
            vec![("cable", "eth0")],
            "eth0 never had link: connect the cable to separate Wi-Fi from the line.",
        ),
        // The order of the interfaces does not matter.
        (
            vec![never_link("eth0", IfaceRole::Ethernet), wifi()],
            "single_health_no_link",
            vec![("cable", "eth0")],
            "eth0 never had link: connect the cable to separate Wi-Fi from the line.",
        ),
        // Task 0209: a Wi-Fi interface that never associated has no cable to connect.
        (
            vec![eth(), never_link("wlo1", IfaceRole::Wifi)],
            "single_health_no_wifi",
            vec![("wifi", "wlo1")],
            "wlo1 never joined a Wi-Fi network: connect it to the Wi-Fi to separate Wi-Fi from the line.",
        ),
        // A path of another role has no advice of its own: keep "add a second path".
        (vec![wifi(), never_link("usb0", IfaceRole::Other)], "single_health", vec![], "Add a second path to separate Wi-Fi from the line."),
        // Task 0249: a second path of the measured role does not separate Wi-Fi from the line.
        (
            vec![eth(), never_link("eth1", IfaceRole::Ethernet)],
            "single_health",
            vec![],
            "Add a second path to separate Wi-Fi from the line.",
        ),
        (vec![wifi(), never_link("wlan1", IfaceRole::Wifi)], "single_health", vec![], "Add a second path to separate Wi-Fi from the line."),
        // The unlinked path of the other role is the advice, whatever comes first.
        (
            vec![eth(), never_link("eth1", IfaceRole::Ethernet), never_link("wlo1", IfaceRole::Wifi)],
            "single_health_no_wifi",
            vec![("wifi", "wlo1")],
            "wlo1 never joined a Wi-Fi network: connect it to the Wi-Fi to separate Wi-Fi from the line.",
        ),
        (
            vec![never_link("wlan1", IfaceRole::Wifi), wifi(), never_link("eth0", IfaceRole::Ethernet)],
            "single_health_no_link",
            vec![("cable", "eth0")],
            "eth0 never had link: connect the cable to separate Wi-Fi from the line.",
        ),
    ];
    for (ifaces, code, extra, advice) in cases {
        let path = ifaces.iter().find(|i| i.ticks > 0).unwrap().iface.clone();
        let mut args = vec![("iface", path.as_str()), ("pct", "99.992"), ("longest", "1"), ("n", "7"), ("inconclusive", "0")];
        args.extend_from_slice(&extra);
        let health = format!(
            "The single measured path {path} was up 99.992% of the time (counting downtime of every cause except the measuring host); longest network-caused outage 1 s (7 incident(s))."
        );
        let r = report(ifaces, one_second_on(&path), 7, 0);
        let h = headline(&r, live(Verdict::SinglePath));
        assert_eq!(h.verdict, Some(Verdict::SinglePath));
        check(&h, code, &args, &format!("{health} {advice}"));
    }
}

#[test]
fn single_path_longest_outage_counts_only_network_caused_episodes() {
    // Task 0209 (ADR 0002): a 900 s inconclusive episode is no network outage. The availability is
    // that of the path (downtime of every cause but the measuring host), so the sentence names the
    // inconclusive count next to it.
    let mut inconclusive = net_ep(Verdict::RouterProblem, 900);
    inconclusive.finding.attribution = Attribution::Inconclusive;
    let mut observer = ep(Verdict::RouterProblem, 1200, IncidentOrigin::Observer, false);
    observer.finding.attribution = Attribution::ObserverConfirmed;
    let load = ep(Verdict::RouterProblem, 20, IncidentOrigin::Network, true);
    let mut other_path = net_ep(Verdict::SinglePath, 50);
    other_path.iface = "wlo1".into();
    let eps = vec![net_ep(Verdict::SinglePath, 3), inconclusive, observer, load, other_path];
    let mut r = report(vec![measured("eth0", IfaceRole::Ethernet, 86_400, 98.9, 900.0)], eps, 1, 1);
    r.inconclusive_incidents = 1;
    let h = headline(&r, None);
    assert_eq!(h.verdict, Some(Verdict::SinglePath));
    check(
        &h,
        "single_health",
        &[("iface", "eth0"), ("pct", "98.900"), ("longest", "3"), ("n", "1"), ("inconclusive", "1")],
        "The single measured path eth0 was up 98.900% of the time (counting downtime of every cause except the measuring host, including 1 incident(s) that could not be attributed to a cause); longest network-caused outage 3 s (1 incident(s)). Add a second path to separate Wi-Fi from the line.",
    );
}

#[test]
fn single_path_with_incidents_and_no_measured_path_counts_incidents() {
    // A cached report without interface figures still has a sentence.
    let r = report(vec![iface(IfaceRole::Ethernet, None)], vec![], 2, 0);
    let h = headline(&r, live(Verdict::SinglePath));
    check(
        &h,
        "single_incidents",
        &[("n", "2")],
        "Single monitored path had 2 incident(s); add a second path to separate Wi-Fi from the line.",
    );
}

#[test]
fn waiting_without_interfaces() {
    let text = "Waiting for enough samples to classify path health.";
    let h = headline(&Report::default(), None);
    assert_eq!(h.verdict, None);
    check(&h, "waiting", &[], text);
    // A live `Unknown` is no live verdict: with no interface there is still nothing to say.
    let h = headline(&Report::default(), live(Verdict::Unknown));
    assert_eq!(h.verdict, None);
    check(&h, "waiting", &[], text);
}

#[test]
fn live_verdict_wins_over_the_dominant_cause() {
    let r = report(vec![iface(IfaceRole::Ethernet, None)], vec![net_ep(Verdict::LineProblem, 60)], 1, 0);
    assert_eq!(headline(&r, None).code, "line");
    let h = headline(&r, live_one(Verdict::Dns));
    assert_eq!(h.verdict, Some(Verdict::Dns));
    // One path takes part in the live verdict: the live layer comes from it alone (ADR 0010).
    assert_eq!(h.code, "single_dns");
    let h = headline(&r, live(Verdict::AllOk));
    assert_eq!(h.verdict, Some(Verdict::AllOk));
    assert_eq!(h.code, "all_ok_earlier");
}

#[test]
fn a_cached_basis_gives_the_headline_of_a_fresh_build_for_every_live_verdict() {
    // The web keeps the basis of a report and asks it again for each request. Two incidents
    // could not be attributed; the live verdict then flips between values.
    let mut r = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, Some(-90.0))], vec![], 0, 0);
    r.inconclusive_incidents = 2;
    let cached = basis(&r);
    for live in [
        None,
        live(Verdict::Unknown),
        live(Verdict::AllOk),
        live(Verdict::WifiProblem),
        live(Verdict::RouterProblem),
        live_one(Verdict::Dns),
        live_one(Verdict::Unknown),
    ] {
        assert_eq!(cached.headline(live), headline(&r, live), "live {live:?}");
    }
    check(
        &cached.headline(live(Verdict::AllOk)),
        "inconclusive",
        &[("n", "2")],
        "2 incident(s) could not be attributed — see the limits listed in the report.",
    );
    // No live verdict: the layer of the report, not "waiting".
    assert_eq!(cached.headline(None).verdict, Some(Verdict::AllOk));
    // A weak Wi-Fi signal still reaches the sentence of a live Wi-Fi verdict.
    assert_eq!(cached.headline(live(Verdict::WifiProblem)).code, "wifi_weak");
}

#[test]
fn an_unknown_live_verdict_is_no_live_verdict() {
    // The monitor starts with `Unknown`: it must not hide what the report knows.
    let r = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)], vec![net_ep(Verdict::RouterProblem, 60)], 1, 0);
    let h = headline(&r, live(Verdict::Unknown));
    assert_eq!(h.verdict, Some(Verdict::RouterProblem));
    assert_eq!(h.code, "router");
    // And it does not make "all_ok_earlier" say "right now": there is no live verdict.
    let ok = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)], vec![], 3, 0);
    assert_eq!(headline(&ok, live(Verdict::Unknown)).code, "all_ok_recorded");
}

#[test]
fn dominant_cause_skips_observer_load_provoked_and_neutral_causes() {
    let eps = vec![
        ep(Verdict::RouterProblem, 600, IncidentOrigin::Observer, false),
        ep(Verdict::Dns, 30, IncidentOrigin::Network, true), // load-provoked: speed test, <= 45 s
        ep(Verdict::AllOk, 300, IncidentOrigin::Network, false),
        ep(Verdict::Unknown, 300, IncidentOrigin::Network, false),
        net_ep(Verdict::LineProblem, 10),
    ];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Verdict::LineProblem));
    assert_eq!(dominant_cause(&Report::default()), None);
}

#[test]
fn a_long_episode_during_a_speed_test_still_counts() {
    let eps = vec![ep(Verdict::Dns, 46, IncidentOrigin::Network, true)];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Verdict::Dns));
}

#[test]
fn dominant_cause_prefers_count_then_duration() {
    // Two short line episodes beat one long router episode.
    let eps = vec![net_ep(Verdict::LineProblem, 5), net_ep(Verdict::LineProblem, 5), net_ep(Verdict::RouterProblem, 900)];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Verdict::LineProblem));
    // Same count: the longer total wins.
    let eps = vec![net_ep(Verdict::LineProblem, 5), net_ep(Verdict::RouterProblem, 900)];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Verdict::RouterProblem));
    // Same count and same total: the later verdict in key order wins.
    let eps = vec![net_ep(Verdict::RouterProblem, 10), net_ep(Verdict::Dns, 10)];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Verdict::Dns));
}

#[test]
fn mixed_names_its_code_and_text() {
    let r = report(vec![iface(IfaceRole::Wifi, None), iface(IfaceRole::Ethernet, None)], vec![net_ep(Verdict::Mixed, 30)], 1, 0);
    let h = headline(&r, None);
    assert_eq!(h.verdict, Some(Verdict::Mixed));
    check(&h, "mixed", &[], "Paths failed at different points at the same time — see the incidents for each path.");
}

#[test]
fn mixed_loses_a_tie_to_a_concrete_layer() {
    // Same count and same total: the concrete layer wins; Mixed has the lowest key.
    let eps = vec![net_ep(Verdict::Mixed, 10), net_ep(Verdict::LineProblem, 10)];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Verdict::LineProblem));
    // More Mixed episodes beat one concrete episode.
    let eps = vec![net_ep(Verdict::Mixed, 10), net_ep(Verdict::Mixed, 10), net_ep(Verdict::LineProblem, 10)];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Verdict::Mixed));
    // `UpstreamProblem` names no single layer beyond the router: it loses a tie to the line and
    // wins one against `Mixed`.
    let eps = vec![net_ep(Verdict::UpstreamProblem, 10), net_ep(Verdict::LineProblem, 10)];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Verdict::LineProblem));
    let eps = vec![net_ep(Verdict::Mixed, 10), net_ep(Verdict::UpstreamProblem, 10)];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Verdict::UpstreamProblem));
    // Task 0299: `SinglePath` names no layer, so it is the vaguest and loses every tie.
    for layer in [Verdict::Mixed, Verdict::UpstreamProblem, Verdict::LineProblem, Verdict::InternetProblem, Verdict::Dns] {
        let eps = vec![net_ep(Verdict::SinglePath, 10), net_ep(layer, 10)];
        assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(layer), "{layer:?}");
    }
}

/// ADR 0009 addendum: `UpstreamProblem` keeps its vote against layers inside the router, and the
/// headline names a located layer beyond the router only when located episodes are at least
/// `LOCATED_SHARE_MIN` of all episodes beyond the router.
#[test]
fn an_upstream_winner_yields_to_a_located_layer_only_with_a_fair_share() {
    let n = |v: Verdict, k: usize| (0..k).map(move |_| net_ep(v, 10));
    let cause = |groups: Vec<(Verdict, usize)>| {
        let eps: Vec<Episode> = groups.into_iter().flat_map(|(v, k)| n(v, k)).collect();
        dominant_cause(&report(vec![], eps, 0, 0))
    };
    use Verdict::{InternetProblem as Internet, LineProblem as Line, RouterProblem as Router, UpstreamProblem as Up};
    // One located episode in four or more beyond the router: too small a share.
    assert_eq!(cause(vec![(Up, 3), (Internet, 1), (Router, 2)]), Some(Up));
    assert_eq!(cause(vec![(Up, 10), (Line, 1), (Router, 4)]), Some(Up));
    assert_eq!(cause(vec![(Up, 20), (Internet, 1)]), Some(Up));
    assert_eq!(cause(vec![(Up, 3), (Line, 1)]), Some(Up));
    // Two in five: the headline names the located layer.
    assert_eq!(cause(vec![(Up, 3), (Line, 2)]), Some(Line));
    // Exactly the share (1 in 3) passes; the located layer with the most votes wins.
    assert_eq!(cause(vec![(Up, 2), (Internet, 1)]), Some(Internet));
    assert_eq!(cause(vec![(Up, 4), (Line, 1), (Internet, 2)]), Some(Internet));
    // The rule applies only when `UpstreamProblem` wins: a router winner stays.
    assert_eq!(cause(vec![(Up, 2), (Line, 2), (Router, 3)]), Some(Router));
    // A located episode that the observer explains does not count.
    let eps = vec![net_ep(Up, 60), attributed(Line, 10, Attribution::ObserverConfirmed)];
    assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(Up));
    // The headline uses the same rule.
    let ifaces = vec![iface(IfaceRole::Wifi, None), iface(IfaceRole::Ethernet, None)];
    let eps = vec![net_ep(Up, 60), net_ep(Up, 60), net_ep(Line, 10)];
    assert_eq!(headline(&report(ifaces, eps, 3, 0), None).verdict, Some(Line));
}

fn attributed(cause: Verdict, secs: i64, attribution: Attribution) -> Episode {
    let mut e = net_ep(cause, secs);
    e.finding.attribution = attribution;
    e
}

#[test]
fn dominant_cause_counts_only_network_caused_attributions() {
    // The long line episode would win by duration. The short DNS episode is a plain network
    // incident. The line episode counts only when its attribution keeps it as a network incident.
    let cases = [
        (Attribution::Network, Verdict::LineProblem),
        (Attribution::NetworkDespiteHost, Verdict::LineProblem),
        (Attribution::HostAndNetwork, Verdict::LineProblem),
        (Attribution::ObserverLikely, Verdict::Dns),
        (Attribution::ObserverConfirmed, Verdict::Dns),
        (Attribution::Inconclusive, Verdict::Dns),
    ];
    for (attribution, want) in cases {
        let eps = vec![attributed(Verdict::LineProblem, 600, attribution), net_ep(Verdict::Dns, 10)];
        assert_eq!(dominant_cause(&report(vec![], eps, 0, 0)), Some(want), "attribution {attribution:?}");
    }
}

#[test]
fn only_excluded_attributions_leave_no_dominant_cause() {
    // The counts follow the shared rule: an observer attribution is an observer incident, an
    // inconclusive one is counted apart, and neither is a network incident.
    let cases = [
        (Attribution::ObserverLikely, (0, 1, 0), "all_ok_observer", "Network stayed healthy (1 observer-host incident(s) excluded)."),
        (Attribution::ObserverConfirmed, (0, 1, 0), "all_ok_observer", "Network stayed healthy (1 observer-host incident(s) excluded)."),
        (
            Attribution::Inconclusive,
            (0, 0, 1),
            "inconclusive",
            "1 incident(s) could not be attributed — see the limits listed in the report.",
        ),
    ];
    for (attribution, (net, obs, inconclusive), code, text) in cases {
        let eps = vec![attributed(Verdict::RouterProblem, 300, attribution)];
        assert_eq!(dominant_cause(&report(vec![], eps.clone(), net, obs)), None, "attribution {attribution:?}");
        // The headline then falls back to the interface count, not to the excluded cause.
        let mut r = report(vec![iface(IfaceRole::Wifi, None), iface(IfaceRole::Ethernet, None)], eps, net, obs);
        r.inconclusive_incidents = inconclusive;
        let h = headline(&r, None);
        assert_eq!(h.verdict, Some(Verdict::AllOk), "attribution {attribution:?}");
        assert_eq!((h.code, h.text.as_str()), (code, text), "attribution {attribution:?}");
        assert!(!h.text.contains("earlier incident"), "an excluded incident is not an earlier network incident");
    }
}

#[test]
fn codes_lists_every_code_that_explain_with_returns() {
    use std::collections::BTreeSet;
    let verdicts = [
        None,
        Some(Verdict::AllOk),
        Some(Verdict::WifiProblem),
        Some(Verdict::WiredProblem),
        Some(Verdict::RouterProblem),
        Some(Verdict::LineProblem),
        Some(Verdict::InternetProblem),
        Some(Verdict::UpstreamProblem),
        Some(Verdict::Dns),
        Some(Verdict::Mixed),
        Some(Verdict::SinglePath),
        Some(Verdict::Unknown),
    ];
    let mut seen = BTreeSet::new();
    for verdict in verdicts {
        for (net, observer, load, inconclusive) in [(0, 0, 0, 0), (2, 0, 0, 0), (0, 1, 0, 0), (0, 0, 1, 0), (0, 0, 0, 1)] {
            for degraded in [None, Some(Degraded { iface: "eth0".into(), pct: "9".into() })] {
                use crate::analyze::attribution::NetworkCause as N;
                let dns = [N::DnsRouter, N::DnsProvider, N::DnsAll].map(|c| (None, None, Some(c)));
                let plain = [(None, None), (Some(-80.0), None), (None, Some(Unmeasured::Nothing)), (None, Some(Unmeasured::Little))];
                for (wifi_signal_med, unmeasured, dns_cause) in plain.map(|(w, u)| (w, u, None)).into_iter().chain(dns) {
                    for (single, evidence) in singles().into_iter().flat_map(|s| evidences().map(|e| (s.clone(), e))) {
                        // A report alone, then a live verdict of two or more paths and of one.
                        // With the stall mark too (task 0364).
                        let stalled = verdict.map(|v| LiveVerdict { host_stalled: true, ..LiveVerdict::new(v, false) });
                        for now in [None, verdict.and_then(live), verdict.and_then(live_one), stalled] {
                            let (degraded, single, evidence) = (degraded.clone(), single.clone(), evidence.clone());
                            let one_path = OnePath { layers: vec![], live: now };
                            let c = Counts {
                                net,
                                observer,
                                load,
                                inconclusive,
                                degraded,
                                wifi_signal_med,
                                single,
                                one_path,
                                evidence,
                                dhcp_change_lead_s: None,
                                unmeasured,
                                dns_cause,
                                all_points_polluted: false,
                                only_polluted_measured: false,
                            };
                            seen.insert(explain_with(verdict, &c).code);
                            seen.insert(explain_with(verdict, &Counts { all_points_polluted: true, ..c.clone() }).code);
                            seen.insert(explain_with(verdict, &Counts { only_polluted_measured: true, ..c }).code);
                        }
                    }
                }
            }
        }
    }
    let listed: BTreeSet<&str> = CODES.iter().copied().collect();
    assert_eq!(seen, listed);
    assert_eq!(listed.len(), CODES.len(), "no code twice");
}

/// No evidence, then each fact of [`Evidence`] alone.
fn evidences() -> [Evidence; 4] {
    [
        Evidence::default(),
        Evidence { other_network: true, ..Default::default() },
        Evidence { dhcp_server_changed: true, ..Default::default() },
        Evidence { router_resets: 2, ..Default::default() },
    ]
}

/// From reports: no measured path, one with nothing unlinked, Wi-Fi with a dead cable, a cable
/// with an idle Wi-Fi, and a cable with a dead second cable (no advice of its own, task 0249).
fn singles() -> [Option<Single>; 5] {
    let wifi = || measured("wlo1", IfaceRole::Wifi, 100, 99.9, 1.0);
    let eth = || measured("eth0", IfaceRole::Ethernet, 100, 99.9, 1.0);
    let of = |ifaces: Vec<IfaceReport>| single::single(&report(ifaces, vec![], 0, 0));
    let s = [
        of(vec![never_link("eth0", IfaceRole::Ethernet)]),
        of(vec![eth()]),
        of(vec![wifi(), never_link("eth0", IfaceRole::Ethernet)]),
        of(vec![eth(), never_link("wlo1", IfaceRole::Wifi)]),
        of(vec![eth(), never_link("eth1", IfaceRole::Ethernet)]),
    ];
    let unlinked: Vec<_> = s.iter().map(|s| s.as_ref().map(|s| s.unlinked.clone())).collect();
    let expected = [None, Some(None), Some(Some(Unlinked::Cable("eth0".into()))), Some(Some(Unlinked::Wifi("wlo1".into()))), Some(None)];
    assert_eq!(unlinked, expected);
    s
}

/// Task 0300 (ADR 0010): a layer that one path named alone says that the router itself is not
/// excluded; the same layer of two paths does not.
#[test]
fn a_layer_of_one_path_says_that_the_router_is_not_excluded() {
    let measured = |role| IfaceReport { ticks: 3600, ..iface(role, None) };
    let one_path = |cause| Episode { one_path: true, ..net_ep(cause, 60) };
    let wifi = || vec![measured(IfaceRole::Wifi)];
    let two = || vec![measured(IfaceRole::Ethernet), measured(IfaceRole::Wifi)];
    let rows = [
        (report(wifi(), vec![one_path(Verdict::LineProblem)], 1, 0), None, "single_line"),
        (report(wifi(), vec![one_path(Verdict::InternetProblem)], 1, 0), None, "single_internet"),
        (report(wifi(), vec![one_path(Verdict::UpstreamProblem)], 1, 0), None, "single_upstream"),
        (report(wifi(), vec![one_path(Verdict::Dns)], 1, 0), None, "single_dns"),
        // Two paths proved the layer together.
        (report(two(), vec![net_ep(Verdict::LineProblem, 60)], 1, 0), None, "line"),
        // A cable that was measured on another day does not prove the one-path episode.
        (report(two(), vec![one_path(Verdict::LineProblem)], 1, 0), None, "single_line"),
        // The live layer: the monitor says how many paths take part now (task 0317), not the
        // paths that the report measured.
        (report(wifi(), vec![], 0, 0), live_one(Verdict::InternetProblem), "single_internet"),
        (report(two(), vec![], 0, 0), live(Verdict::InternetProblem), "internet"),
        // Wi-Fi alone now; the cable was measured earlier and is unplugged.
        (report(two(), vec![], 0, 0), live_one(Verdict::InternetProblem), "single_internet"),
        // Two paths take part now; an earlier episode of one path named the same layer.
        (report(two(), vec![one_path(Verdict::LineProblem)], 1, 0), live(Verdict::LineProblem), "line"),
        // Ethernet alone; the Wi-Fi adapter never associated.
        (
            report(vec![measured(IfaceRole::Ethernet), iface(IfaceRole::Wifi, None)], vec![], 0, 0),
            live_one(Verdict::LineProblem),
            "single_line",
        ),
    ];
    for (r, live, code) in rows {
        let h = headline(&r, live);
        assert_eq!(h.code, code, "{live:?} {:?}", r.episodes);
        assert_eq!(h.text.ends_with(ROUTER_NOT_EXCLUDED), code.starts_with("single_"), "{}", h.text);
    }
}

/// Task 0420: the live-only rule (the alert) gives the words of a report with the same live
/// verdict and no facts of its own; `Unknown` gives no headline (no alert).
#[test]
fn the_live_only_headline_is_the_headline_of_a_basis_without_facts() {
    let basis = Basis { layer: None, counts: Counts::default() };
    for v in Verdict::ALL {
        for (one_path, host_stalled) in [(false, false), (true, false), (false, true), (true, true)] {
            let now = LiveVerdict { host_stalled, ..LiveVerdict::new(v, one_path) };
            let want = (v != Verdict::Unknown).then(|| basis.headline(Some(now)));
            assert_eq!(live_only::headline(now), want, "{now:?}");
        }
    }
    let stalled = LiveVerdict { host_stalled: true, ..LiveVerdict::new(Verdict::WifiProblem, true) };
    assert_eq!(live_only::headline(stalled).map(|h| h.code), Some("live_host_stalled"));
}
