//! A clean or load-only single path advises by the role of that path (task 0294).

use super::*;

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
