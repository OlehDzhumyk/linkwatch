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

/// The signal in the interface line prints as `verdict::printed_dbm` does (task 0361). The ties
/// (-74.5, -72.5, -75.5, -74.75) are the parity rows of the UI copy (`src/web/ui/test/views.mjs`).
#[test]
fn the_interface_line_prints_the_signal_as_the_one_dbm_rule() {
    let rows = [
        (-74.6, "-74.6"),
        (-74.96, "-74.9"),
        (-75.0, "-75"),
        (-80.4, "-80"),
        (-60.2, "-60"),
        (-74.5, "-74"),
        (-72.5, "-72"),
        (-75.5, "-76"),
        (-74.75, "-74.8"),
    ];
    for (med, text) in rows {
        let i = IfaceReport { iface: "wlo1".into(), role: Some(IfaceRole::Wifi), ticks: 3600, signal_med: Some(med), ..Default::default() };
        let r = Report { ifaces: vec![i], ..Default::default() };
        let line = findings(&r).into_iter().find(|m| m.code == "f_iface_sig").expect("f_iface_sig");
        assert_eq!(line.args["sig"], text, "signal {med}");
    }
}
