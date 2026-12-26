//! A point with no measured time prints "no data": no number and no status (task 0268).
//! Synthetic data only.

use super::*;
use serde_json::Value;

/// A measured cable session, and one whose interface never had a tick with probes.
fn sessions() -> [SessionResult; 2] {
    let measured = mk_session("m1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.95, 0, None, None)], vec![]);
    let silent = IfaceReport { iface: "wlo1".into(), role: Some(IfaceRole::Wifi), ..Default::default() };
    let unmeasured = mk_session("m2", "bedroom", None, 8.0, vec![silent], vec![]);
    [measured, unmeasured]
}

fn pack_of(sessions: &[SessionResult], lang: SupportLang) -> SupportPack {
    let input = SupportInput { sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { lang, redaction: Some(RedactionLevel::None), ..Default::default() })
}

/// The line, table row or table line of `doc` that starts with `start`.
fn row<'a>(doc: &'a str, start: &str) -> &'a str {
    doc.lines().find(|l| l.starts_with(start)).unwrap_or_else(|| panic!("no row {start}: {doc}"))
}

#[test]
fn a_point_without_measured_time_says_no_data_in_every_format() {
    for (lang, no_data, good, bad) in [
        (SupportLang::En, "no data", "Good", ["Good", "Degraded", "Poor"]),
        (SupportLang::Uk, "немає даних", "Добре", ["Добре", "Погіршено", "Погано"]),
    ] {
        let pack = pack_of(&sessions(), lang);
        let (md, html) = (render_markdown(&pack), render_html(&pack));
        for (format, measured, unmeasured) in [
            ("text", row(&pack.short_text, "- kitchen"), row(&pack.short_text, "- bedroom")),
            ("md", row(&md, "| kitchen |"), row(&md, "| bedroom |")),
            ("html", row(&html, "<tr><td>kitchen<"), row(&html, "<tr><td>bedroom<")),
        ] {
            assert!(measured.contains("99.95%") && measured.contains(good), "{format}: {measured}");
            assert!(!measured.contains(no_data), "{format}: {measured}");
            assert!(unmeasured.contains(no_data), "{format}: {unmeasured}");
            assert!(!unmeasured.contains("0.0") && !unmeasured.contains('%'), "{format}: {unmeasured}");
            assert!(!unmeasured.contains("8.0"), "the session span is not measured time, {format}: {unmeasured}");
            assert!(bad.iter().all(|w| !unmeasured.contains(w)), "{format}: {unmeasured}");
        }

        let json: Value = serde_json::to_value(&pack).unwrap();
        let (measured, unmeasured) = (&json["points"][0], &json["points"][1]);
        assert_eq!((&measured["hours"], &measured["availability_pct"], &measured["status"]), (&8.0.into(), &99.95.into(), &good.into()));
        assert_eq!((&measured["outages_per_h"], &measured["micro_per_h"]), (&0.0.into(), &0.0.into()));
        assert_eq!(unmeasured["status"], no_data);
        for field in ["hours", "availability_pct", "outages_per_h", "micro_per_h"] {
            assert!(unmeasured[field].is_null(), "{field}: {unmeasured}");
        }
    }
}

#[test]
fn a_single_session_without_measured_time_says_no_data() {
    let [_, unmeasured] = sessions();
    for ifaces in [unmeasured.report.ifaces.clone(), vec![]] {
        let mut sv = unmeasured.clone();
        sv.report.ifaces = ifaces;
        let pack = pack_of(std::slice::from_ref(&sv), SupportLang::En);
        assert_eq!(row(&pack.short_text, "- bedroom"), "- bedroom: no data");
        assert_eq!(pack.points[0].status, "no data");
    }
}

/// The comparison of the analyzer and the before/after check read the same 0.0: neither may
/// state it.
#[test]
fn no_finding_quotes_numbers_of_a_point_without_measured_time() {
    let [mut first, mut second] = sessions();
    for sv in [&mut first, &mut second] {
        sv.meta.as_mut().unwrap().point = Some("B1/F1/K".into());
    }
    second.report.from = first.report.to.map(|t| t + Duration::hours(1));
    second.report.to = second.report.from.map(|t| t + Duration::hours(8));
    let findings = pack_of(&[first, second], SupportLang::En).findings;
    assert!(findings.iter().all(|f| !f.contains("0.00%") && !f.contains("Before/After")), "{findings:?}");
}

/// Points A (98 %), B (no measured time, the longest span), C (90 %): the best/worst line names A
/// and C, and the unmeasured span of B does not hide the short-run warning (task 0281).
#[test]
fn best_worst_line_skips_a_point_without_measured_time() {
    let a = mk_session("a", "A", None, 1.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 98.0, 0, None, None)], vec![]);
    let silent = IfaceReport { iface: "wlo1".into(), role: Some(IfaceRole::Wifi), ..Default::default() };
    let b = mk_session("b", "B", None, 8.0, vec![silent], vec![]);
    let c = mk_session("c", "C", None, 1.0, vec![mk_iface("wlo2", IfaceRole::Wifi, 90.0, 0, None, None)], vec![]);
    let pack = pack_of(&[a, b, c], SupportLang::En);
    let line =
        pack.findings.iter().find(|f| f.contains("Best vs worst")).unwrap_or_else(|| panic!("no best/worst line: {:?}", pack.findings));
    assert!(line.contains("A (98.00%") && line.contains("C (90.00%") && !line.contains("B ("), "{line}");
    assert!(pack.readiness.warnings.iter().any(|w| w.starts_with("Short capture")), "{:?}", pack.readiness.warnings);
}
