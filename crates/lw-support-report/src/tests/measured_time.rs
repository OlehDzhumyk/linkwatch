//! Task 0470 (docs/design/not-measured-time.md §5): the support pack shows the coverage of a point
//! row whose path was not measured for a minute or more, in every format and language, and a cable
//! measured for less than half the time is no healthy cable. Synthetic data only.

use super::wifi_only::point;
use super::*;
use crate::analyze::{Coverage, TrustLevel};

/// A path of `span_s` seconds with `no_link_s` of them without link.
fn coverage(span_s: u64, no_link_s: u64) -> Coverage {
    Coverage { span_s, measured_s: span_s - no_link_s, no_link_s, ..Default::default() }
}

fn pack_of(sessions: &[SessionResult], lang: SupportLang) -> SupportPack {
    let input = SupportInput { sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { lang, ..Default::default() })
}

/// One healthy Wi-Fi session of 8 h without incidents, with `no_link_s` of its time without link.
fn wifi_session(no_link_s: u64) -> SessionResult {
    let mut wifi = mk_iface("wlo1", IfaceRole::Wifi, 99.9, 0, Some(-55.0), None);
    wifi.coverage = coverage(28_800, no_link_s);
    mk_session("s1", "kitchen", None, 8.0, vec![wifi], vec![])
}

#[test]
fn the_point_row_shows_its_coverage_only_from_one_minute_not_measured() {
    let en = "wlo1: measured 4:00:00 of 8:00:00 (50%). Not measured: no link or address 4:00:00, no result 0:00:00, observer fault 0:00:00, monitor not running 0:00:00.";
    let uk = "wlo1: виміряно 4:00:00 із 8:00:00 (50%). Не виміряно: немає з'єднання або адреси 4:00:00, немає результату 0:00:00, збій спостерігача 0:00:00, монітор не працював 0:00:00.";
    // (name, not measured, language, the coverage sentence, the short-text words)
    let rows = [
        ("half not measured, EN", 14_400, SupportLang::En, Some(en), Some("measured 50% of the time")),
        ("half not measured, UK", 14_400, SupportLang::Uk, Some(uk), Some("виміряно 50% часу")),
        ("59 s is noise", 59, SupportLang::En, None, None),
        ("60 s is a note", 60, SupportLang::En, Some("wlo1: measured 7:59:00 of 8:00:00 (99%)."), Some("measured 99% of the time")),
    ];
    let mut bad = Vec::new();
    for (name, no_link_s, lang, sentence, short) in rows {
        let p = pack_of(&[wifi_session(no_link_s)], lang);
        let row = p.points.first().expect("one point row");
        if row.coverage.is_some() != sentence.is_some() {
            bad.push(format!("{name}: row coverage {:?}", row.coverage));
        }
        let (md, html) = (render_markdown(&p), render_html(&p));
        let html_sentence = sentence.map(|s| s.replace('\'', "&#39;"));
        let shown = [md.contains(sentence.unwrap_or("Not measured:")), html.contains(html_sentence.as_deref().unwrap_or("Not measured:"))];
        if shown != [sentence.is_some(); 2] {
            bad.push(format!("{name}: Markdown and HTML show the sentence: {shown:?}"));
        }
        let words = ["measured 50% of the time", "виміряно 50% часу", "measured 99% of the time"];
        let in_short: Vec<&str> = words.into_iter().filter(|w| p.short_text.contains(w)).collect();
        if in_short != short.into_iter().collect::<Vec<_>>() {
            bad.push(format!("{name}: short text {in_short:?}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The healthy cable beside a failed Wi-Fi makes the fault Wi-Fi only (`do_not_file_isp_line_ticket`)
/// only when the cable was measured for at least half the time (`COVERAGE_MIN_CLAIM_PCT`).
#[test]
fn a_cable_measured_less_than_half_the_time_does_not_clear_the_line() {
    // (name, cable seconds without link of 28 800, the fault is called Wi-Fi only)
    let rows =
        [("all measured", 0, true), ("50% measured", 14_400, true), ("49% measured", 14_689, false), ("10% measured", 25_920, false)];
    let mut bad = Vec::new();
    for (name, no_link_s, want) in rows {
        let mut s = point("b", TrustLevel::Clean, true, true);
        s.report.ifaces[1].coverage = coverage(28_800, no_link_s);
        let got = pack_of(&[s], SupportLang::En).readiness.do_not_file_isp_line_ticket;
        if got != want {
            bad.push(format!("{name}: Wi-Fi only {got}, want {want}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
