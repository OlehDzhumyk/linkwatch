//! The signal of a point row reads right next to its status word (task 0373 f4, task 0516): a
//! median that makes the point "Degraded" (below -67 dBm) must not print as -67, and one that
//! makes it "Poor" (-75 dBm or weaker) keeps the rule of `printed_dbm`. Synthetic data only.

use super::*;

/// (median signal dBm, printed text, status in English). A reader who applies the limit to the
/// printed number gets the status of the row.
const ROWS: [(f64, &str, &str); 7] = [
    (-67.4, "-67.4", "Degraded"),
    (-67.04, "-67.1", "Degraded"),
    (-66.6, "-67", "Good"),
    (-67.0, "-67", "Good"),
    (-74.6, "-74.6", "Degraded"),
    (-75.4, "-75", "Poor"),
    (-80.4, "-80", "Poor"),
];

#[test]
fn a_point_row_prints_a_signal_that_reads_as_its_status() {
    for (sig, text, status) in ROWS {
        let sv = mk_session("l1", "kitchen", None, 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 100.0, 0, Some(sig), None)], vec![]);
        let input = SupportInput { sessions: &[sv], site: None, router_audit: None, cve: None, router_log: &[] };
        let pack = build_pack(&input, &SupportOpts { audience: Audience::Admin, lang: SupportLang::En, ..Default::default() });
        assert_eq!(pack.points[0].status, status, "{sig}");
        let needle = format!("{text} dBm");
        for (name, out) in [("short", pack.short_text.clone()), ("markdown", render_markdown(&pack)), ("html", render_html(&pack))] {
            let hit = out.match_indices(&needle).any(|(i, _)| !out[..i].ends_with(|c: char| c.is_ascii_digit() || c == '.'));
            assert!(hit, "{sig} {name}: no {needle:?} in {out}");
        }
    }
}
