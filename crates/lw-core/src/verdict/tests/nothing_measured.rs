//! A session in which no path was ever measured (task 0383), or almost nothing was (task 0390),
//! never gets a healthy headline.

use super::*;
use crate::analyze::{to_markdown, with_headline};

const TEXT: &str = "No path was measured: no interface had link and an address during this session.";

/// A configured path that was seen for `n` ticks, but never with link and an address.
fn unlinked(name: &str, role: IfaceRole, n: u64) -> IfaceReport {
    IfaceReport { iface: name.into(), role: Some(role), no_link_ticks: n, ..Default::default() }
}

/// A path that had link for the whole run (all ticks measured, no outage).
fn linked(name: &str, role: IfaceRole) -> IfaceReport {
    IfaceReport { iface: name.into(), role: Some(role), ticks: 600, availability_pct: 100.0, had_link: true, ..Default::default() }
}

#[test]
fn a_session_without_a_measured_path_says_so_on_every_surface() {
    let both = report(vec![unlinked("wlan0", IfaceRole::Wifi, 600), unlinked("eth0", IfaceRole::Ethernet, 600)], vec![], 0, 0);
    let one = report(vec![unlinked("eth0", IfaceRole::Ethernet, 600)], vec![], 0, 0);
    // Link (carrier) but never an address: still nothing measured.
    let mut no_addr = unlinked("eth0", IfaceRole::Ethernet, 600);
    no_addr.had_link = true;
    let no_addr = report(vec![no_addr, unlinked("wlan0", IfaceRole::Wifi, 600)], vec![], 0, 0);
    // Report alone, the live `Unknown` of the monitor, and a live healthy verdict: one sentence.
    for (name, r) in [("both", &both), ("one", &one), ("no address", &no_addr)] {
        for now in [None, live(Verdict::Unknown), live(Verdict::AllOk)] {
            let h = headline(r, now);
            assert_eq!(h.verdict, Some(Verdict::Unknown), "{name} {now:?}");
            check(&h, "nothing_measured", &[], TEXT);
            assert_eq!(basis(r).headline(now), h, "{name}: a cached basis says the same");
        }
        // Markdown and JSON reports (`analyze`) say the same.
        assert!(to_markdown(r).contains(TEXT), "{name}: markdown");
        let json = serde_json::to_value(with_headline(r)).unwrap();
        assert_eq!(json["verdict_code"], "nothing_measured", "{name}");
        assert_eq!(json["verdict"], "unknown", "{name}");
    }
}

#[test]
fn a_measured_path_or_a_live_failure_keeps_its_own_headline() {
    // One cable never had link, the Wi-Fi was fine all run: the healthy headline stays.
    let r = report(vec![unlinked("eth0", IfaceRole::Ethernet, 600), linked("wlo1", IfaceRole::Wifi)], vec![], 0, 0);
    check(&headline(&r, None), "all_ok_clean", &[], "All monitored paths are healthy with no drops recorded.");
    // A live verdict that names a failure is never hidden behind "nothing measured".
    let r = report(vec![unlinked("wlan0", IfaceRole::Wifi, 30), unlinked("eth0", IfaceRole::Ethernet, 30)], vec![], 0, 0);
    let h = headline(&r, live(Verdict::RouterProblem));
    assert_eq!(h.verdict, Some(Verdict::RouterProblem));
    assert_eq!(h.code, "router");
}

const LITTLE: &str = "Almost nothing was measured: the paths had link and an address for under 5% of this session.";

/// A path that had link and an address for `ticks` ticks and was seen without them for `no_link`.
fn partly(name: &str, role: IfaceRole, ticks: u64, no_link: u64) -> IfaceReport {
    IfaceReport { ticks, availability_pct: 100.0, had_link: true, no_link_ticks: no_link, ..unlinked(name, role, 0) }
}

#[test]
fn a_session_that_measured_almost_nothing_says_so_on_every_surface() {
    // Link in the first minute of a 20 h run only (task 0383 Follow-ups).
    let one = report(vec![partly("eth0", IfaceRole::Ethernet, 60, 71_940)], vec![], 0, 0);
    // The best path is one tick under the limit.
    let under = report(vec![partly("eth0", IfaceRole::Ethernet, 59, 1141), unlinked("wlan0", IfaceRole::Wifi, 600)], vec![], 0, 0);
    // Every path under the limit: 3 % and 2 %.
    let all = report(vec![partly("eth0", IfaceRole::Ethernet, 36, 1164), partly("wlan0", IfaceRole::Wifi, 24, 1176)], vec![], 0, 0);
    for (name, r) in [("first minute", &one), ("just under", &under), ("every path under", &all)] {
        for now in [None, live(Verdict::Unknown), live(Verdict::AllOk)] {
            let h = headline(r, now);
            assert_eq!(h.verdict, Some(Verdict::Unknown), "{name} {now:?}");
            check(&h, "little_measured", &[("pct", "5")], LITTLE);
            assert_eq!(basis(r).headline(now), h, "{name}: a cached basis says the same");
        }
        assert!(to_markdown(r).contains(LITTLE), "{name}: markdown");
        let json = serde_json::to_value(with_headline(r)).unwrap();
        assert_eq!(json["verdict_code"], "little_measured", "{name}");
        assert_eq!(json["verdict"], "unknown", "{name}");
    }
}

#[test]
fn enough_measured_time_an_episode_or_a_live_failure_keeps_its_own_headline() {
    // The best path exactly at the limit (60 of 1200 ticks), and above it: healthy.
    for ticks in [60, 600] {
        let ifaces = vec![partly("eth0", IfaceRole::Ethernet, ticks, 1200 - ticks), unlinked("wlan0", IfaceRole::Wifi, 600)];
        let h = headline(&report(ifaces, vec![], 0, 0), None);
        check(&h, "all_ok_clean", &[], "All monitored paths are healthy with no drops recorded.");
    }
    // A report episode keeps the sentence of its layer, however little was measured.
    let ifaces = || vec![partly("eth0", IfaceRole::Ethernet, 60, 71_940), partly("wlan0", IfaceRole::Wifi, 60, 71_940)];
    let r = report(ifaces(), vec![net_ep(Verdict::LineProblem, 30)], 1, 0);
    assert_eq!(headline(&r, None).code, "line");
    // So does a live verdict that names a failure.
    let h = headline(&report(ifaces(), vec![], 0, 0), live(Verdict::RouterProblem));
    assert_eq!((h.verdict, h.code), (Some(Verdict::RouterProblem), "router"));
    // An interface that only events name has no seen tick: it has no share and is not the best path.
    let mut with_stray = ifaces();
    with_stray.push(IfaceReport { iface: "usb0".into(), ..Default::default() });
    assert_eq!(headline(&report(with_stray, vec![], 0, 0), None).code, "little_measured");
    // No seen tick at all (an empty session) is unchanged.
    let r = report(vec![iface(IfaceRole::Ethernet, None), iface(IfaceRole::Wifi, None)], vec![], 0, 0);
    assert_eq!(headline(&r, None).code, "all_ok_clean");
}

/// Task 0398: the best single path, over the longest seen time of any path, decides.
#[test]
fn the_best_path_alone_decides_whether_enough_was_measured() {
    use IfaceRole::{Ethernet, Wifi};
    let mut idle = vec![linked("eth0", Ethernet)];
    idle.extend((1..=20).map(|n| unlinked(&format!("eth{n}"), Ethernet, 600)));
    let cases = [
        ("a good cable and 20 paths without carrier", idle, "all_ok_clean"),
        ("50 % and 0 %", vec![partly("eth0", Ethernet, 300, 300), unlinked("wlan0", Wifi, 600)], "all_ok_clean"),
        // A restart after 20 h found a USB adapter: all its 10 min are measured.
        ("a path of a short later run", vec![unlinked("wlan0", Wifi, 72_600), partly("eth1", Ethernet, 600, 0)], "little_measured"),
        (
            "half of a short path in a long session",
            vec![unlinked("wlan0", Wifi, 20_000), partly("eth0", Ethernet, 300, 300)],
            "little_measured",
        ),
    ];
    for (name, ifaces, code) in cases {
        assert_eq!(headline(&report(ifaces, vec![], 0, 0), None).code, code, "{name}");
    }
}
