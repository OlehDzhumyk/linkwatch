//! The printed dBm value and the weak-signal rule agree (task 0352, from 0293 r1 f5).

use super::*;
use crate::analyze::{BandStats, to_markdown};
use crate::limits::is_weak_signal;

/// (median signal, printed text). The last three are at and around the limit of -75 dBm.
const ROWS: [(f64, &str); 7] =
    [(-80.4, "-80"), (-74.0, "-74"), (-74.5, "-74"), (-75.4, "-75"), (-75.0, "-75"), (-74.6, "-74.6"), (-74.96, "-74.9")];

#[test]
fn a_printed_signal_reads_as_weak_only_when_the_signal_is_weak() {
    for (sig, text) in ROWS {
        assert_eq!(printed_dbm(sig), text, "{sig}");
        assert_eq!(is_weak_signal(text.parse().unwrap()), is_weak_signal(sig), "{sig}");
    }
}

/// The headline and the per-band Markdown table print the value of the rule above.
#[test]
fn the_headline_and_the_markdown_band_table_print_the_same_signal() {
    for (sig, text) in ROWS {
        let mut wifi = iface(IfaceRole::Wifi, Some(sig));
        wifi.bands = vec![BandStats { band: "5 GHz".into(), signal_med: Some(sig), ..Default::default() }];
        let r = report(vec![iface(IfaceRole::Ethernet, None), wifi], vec![net_ep(Verdict::WifiProblem, 20)], 1, 0);
        let h = headline(&r, None);
        assert_eq!(h.args.get("dbm").map(String::as_str), is_weak_signal(sig).then_some(text), "{sig}");
        let md = to_markdown(&r);
        assert!(md.contains(&format!("| {text} dBm |")), "{sig}: {md}");
    }
}

/// The degraded limit (task 0373 f4): a degraded signal never prints as the limit itself, a good
/// one may. (median signal, printed text); the limit is below -67, so -67 itself is good.
#[test]
fn a_printed_signal_reads_as_degraded_only_when_the_signal_is_degraded() {
    use crate::verdict::{SignalLimit, printed_dbm_for, printed_point_dbm};
    let rows = [(-67.4, "-67.4"), (-67.04, "-67.1"), (-67.5, "-68"), (-67.0, "-67"), (-66.6, "-67"), (-60.2, "-60")];
    for (sig, text) in rows {
        assert_eq!(printed_dbm_for(sig, SignalLimit::Degraded), text, "{sig}");
        let reads_degraded = text.parse::<f64>().unwrap() < -67.0;
        assert_eq!(reads_degraded, sig < -67.0, "{sig}");
        assert_eq!(printed_point_dbm(sig), text, "{sig}");
    }
    // The weak limit keeps its print for the same values (the UI parity table).
    assert_eq!(printed_point_dbm(-74.6), "-74.6");
    assert_eq!(printed_point_dbm(-75.4), "-75");
}
