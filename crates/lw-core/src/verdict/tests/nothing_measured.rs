//! A session in which no path was ever measured never gets a healthy headline (task 0383).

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
        for now in [None, live(Verdict::Unknown), live(Verdict::AllOk), live_one(Verdict::SinglePath)] {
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
