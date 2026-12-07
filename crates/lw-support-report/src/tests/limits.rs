//! The pack reads the weak signal and the high retry rate at their limits the same way as the
//! core (`lw_core::limits`, tasks 0293 and 0131). Synthetic data only.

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

/// At exactly 60 retries per minute the rate is high, as the anomaly detector says.
#[test]
fn a_retry_rate_of_60_per_minute_is_high() {
    for (retries, high, status) in [(60.0, true, "Degraded"), (59.9, false, "Good")] {
        let p = pack(-50.0, retries);
        assert_eq!(wifi_ask(&p), high, "{retries}/min: {:?}", p.asks);
        assert_eq!(p.points[0].status, status, "{retries}/min");
    }
}
