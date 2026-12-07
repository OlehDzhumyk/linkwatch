//! The pack reads the weak signal and the high retry rate at their limits the same way as the
//! core (`lw_core::limits`, tasks 0293 and 0131), and its own limits as their constants say
//! (task 0348). Synthetic data only.

use super::*;

/// One clean Wi-Fi session (no outages) with this median signal and retry rate, for the admin.
fn pack(signal: f64, retries: f64) -> SupportPack {
    let wifi = mk_iface("wlo1", IfaceRole::Wifi, 100.0, 0, Some(signal), Some(retries));
    let sessions = [mk_session("w1", "kitchen", None, 8.0, vec![wifi], vec![])];
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { audience: SupportAudience::Admin, lang: SupportLang::En, ..Default::default() })
}

fn wifi_ask(p: &SupportPack) -> bool {
    p.asks.iter().any(|a| a.code == "admin_wifi_channel_placement")
}

/// At exactly -75 dBm the signal is weak, as the attribution and the headline say: the pack
/// asks for Wi-Fi work and the point is poor.
#[test]
fn a_signal_at_minus_75_dbm_is_weak() {
    for (signal, weak, status) in [(-75.0, true, "Poor"), (-74.0, false, "Degraded")] {
        let p = pack(signal, 0.0);
        assert_eq!(wifi_ask(&p), weak, "{signal} dBm: {:?}", p.asks);
        assert_eq!(p.points[0].status, status, "{signal} dBm");
    }
}

/// Task 0352 (0293 r1 f5): the pack never prints "-75" for a signal that it does not call weak.
/// The ticket text, both tables, the Wi-Fi ask and the before/after line print the same value.
#[test]
fn the_pack_prints_a_signal_near_the_limit_as_the_rule_reads_it() {
    for (signal, text) in [(-75.4, "-75 dBm"), (-75.0, "-75 dBm"), (-74.6, "-74.6 dBm")] {
        // Many retries give the Wi-Fi ask also when the signal is not weak.
        let p = pack(signal, 100.0);
        let rationale = &p.asks.iter().find(|a| a.code == "admin_wifi_channel_placement").expect("the Wi-Fi ask").rationale;
        for doc in [&p.short_text, &render_markdown(&p), &render_html(&p), rationale] {
            assert!(doc.contains(text), "{signal}: {doc}");
            assert_eq!(doc.contains("-75 dBm"), text == "-75 dBm", "{signal}: {doc}");
        }
        let line = crate::i18n::before_after_summary(SupportLang::En, "kitchen", 99.0, 99.0, 0, 0, Some(signal), Some(signal), None, None);
        let number = text.trim_end_matches(" dBm");
        assert!(line.contains(&format!("Wi-Fi {number} → {number} dBm")), "{line}");
    }
}

/// At exactly 60 retries per minute the rate is high, as the anomaly detector says.
#[test]
fn a_retry_rate_of_60_per_minute_is_high() {
    for (retries, high, status) in [(60.0, true, "Degraded"), (59.9, false, "Good")] {
        let p = pack(-50.0, retries);
        assert_eq!(wifi_ask(&p), high, "{retries}/min: {:?}", p.asks);
        assert_eq!(p.points[0].status, status, "{retries}/min");
    }
}

/// One clean wired session of 8 h with these numbers: the status of its point.
fn wired_status(availability: f64, outages: u32, micro: u32, loaded_rtt_ms: Option<f64>) -> String {
    let mut eth = mk_iface("eth0", IfaceRole::Ethernet, availability, outages, None, None);
    eth.micro_drops = micro;
    eth.loaded_net_rtt_med = loaded_rtt_ms;
    let sessions = [mk_session("e1", "kitchen", None, 8.0, vec![eth], vec![])];
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts::default()).points.remove(0).status
}

/// Task 0348: each status limit of a point, on both sides. The availability band is 99.9 %, as
/// the web UI says (owner 2026-12-07); with the old 99.8 % the 99.85 % row was "Good".
#[test]
fn each_point_status_limit_has_the_value_of_its_constant() {
    // (availability, outages, micro-drops in 8 h, loaded RTT, status)
    let rows = [
        (99.9, 0, 0, None, "Good"),
        (99.89, 0, 0, None, "Degraded"),
        (99.85, 0, 0, None, "Degraded"),
        (99.8, 0, 0, None, "Degraded"),
        (99.0, 0, 0, None, "Degraded"),
        (98.99, 0, 0, None, "Poor"),
        (100.0, 1, 0, None, "Good"),
        (100.0, 2, 0, None, "Degraded"),
        (100.0, 7, 0, None, "Degraded"),
        (100.0, 8, 0, None, "Poor"),
        (100.0, 0, 7, None, "Good"),
        (100.0, 0, 8, None, "Degraded"),
        (100.0, 0, 0, Some(149.9), "Good"),
        (100.0, 0, 0, Some(150.0), "Degraded"),
    ];
    for (availability, outages, micro, rtt, status) in rows {
        assert_eq!(wired_status(availability, outages, micro, rtt), status, "{availability} % {outages} {micro} {rtt:?}");
    }
}

/// Bufferbloat starts at 150 ms and at 3 times the idle RTT, both limits included.
#[test]
fn bufferbloat_starts_at_its_limits() {
    // (loaded peak ms, idle ms, bufferbloat)
    let rows = [
        (150.0, None, true),
        (149.9, None, false),
        (150.0, Some(50.0), true),
        (150.0, Some(50.1), false),
        (300.0, Some(100.0), true),
        (299.9, Some(100.0), false),
        (149.9, Some(10.0), false),
    ];
    for (loaded, idle, want) in rows {
        assert_eq!(crate::pack_limits::is_bufferbloat(loaded, idle), want, "{loaded} ms, idle {idle:?}");
    }
}
