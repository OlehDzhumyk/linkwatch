//! Rows of the plain findings at their limits.

use super::*;

fn wifi_with_retries(per_min: f64) -> Report {
    let i = IfaceReport {
        iface: "wlo1".into(),
        role: Some(IfaceRole::Wifi),
        ticks: 3600,
        retry_rate_per_min: Some(per_min),
        ..Default::default()
    };
    Report { ifaces: vec![i], ..Default::default() }
}

/// The retry finding uses the same limit and comparison as the support pack
/// (`lw_core::limits::is_high_retry_rate`): at exactly 60 per minute both say high (task 0131).
#[test]
fn high_retries_are_a_finding_from_60_per_minute() {
    for (per_min, high) in [(59.9, false), (60.0, true), (61.0, true)] {
        let has = findings(&wifi_with_retries(per_min)).iter().any(|m| m.code == "f_retries");
        assert_eq!(has, high, "{per_min} retries per minute");
    }
}
