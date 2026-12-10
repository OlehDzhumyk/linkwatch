//! Task 0428 (design canary-mark-and-stats §1.2 rule 2): the marks in a pack. A planted note
//! reaches the `admin` pack only; never an `isp` or `landlord` pack, in any format.

use super::*;
use crate::model::{MarkSource, Msg};
use crate::session::evidence::marks::MarkRow;

const PLANT: &str = "PLANTED-NOTE-m4rk";

fn row() -> MarkRow {
    let msg = Msg { code: "mk_no_fault".into(), text: "linkwatch saw no fault at this time.".into(), ..Default::default() };
    MarkRow {
        id: "m-20260301T120000Z-0001".into(),
        at: "2026-03-01T12:00:00Z".parse().unwrap(),
        source: MarkSource::Web,
        late: false,
        note: Some(PLANT.into()),
        outcome: "no_fault".into(),
        incident: None,
        msg,
    }
}

fn pack(audience: Audience, lang: SupportLang) -> SupportPack {
    let sessions = [mk_session("s1", "kitchen", None, 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 0, None, None)], vec![])];
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    let mut p = build_pack(&input, &SupportOpts { audience, lang, ..Default::default() });
    p.add_marks(&[row()]);
    p
}

fn formats(pack: &SupportPack) -> [(&'static str, String); 4] {
    [
        ("text", pack.short_text.clone()),
        ("md", render_markdown(pack)),
        ("html", render_html(pack)),
        ("json", serde_json::to_string(pack).unwrap()),
    ]
}

#[test]
fn a_planted_mark_note_never_reaches_an_isp_or_landlord_pack_in_any_format() {
    for audience in [Audience::Isp, Audience::Landlord] {
        for lang in [SupportLang::En, SupportLang::Uk] {
            let p = pack(audience, lang);
            for (fmt, out) in formats(&p) {
                assert!(!out.contains(PLANT), "{audience:?} {lang:?} {fmt}: {out}");
                assert!(out.contains("12:00:00"), "{audience:?} {lang:?} {fmt}: the mark time is listed");
            }
        }
    }
}

#[test]
fn an_admin_pack_holds_the_note_and_the_line_in_its_language() {
    let p = pack(Audience::Admin, SupportLang::Uk);
    for (fmt, out) in formats(&p) {
        assert!(out.contains(PLANT), "{fmt}: {out}");
    }
    assert!(render_markdown(&p).contains("linkwatch не бачив збою в цей час."));
    let en = pack(Audience::Admin, SupportLang::En);
    assert!(render_markdown(&en).contains("linkwatch saw no fault at this time."));
}

/// Review 0428 r1 f4: a full incident table never cuts the marks part of the ticket text (as the
/// evidence part, review 0427b r1 f2). The headline grows step by step; whenever an incident row
/// is in the text, the whole marks part with its note is too.
#[test]
fn a_full_incident_table_keeps_the_marks_part_of_the_ticket_text() {
    let outage = |at: String| {
        mk_ep("wlo1", IfaceRole::Wifi, at.parse().unwrap(), 60, PathState::LanDown, Verdict::WifiProblem, IncidentOrigin::Network, false)
    };
    let eps = (0..12).map(|i| outage(format!("2026-03-{:02}T08:00:00Z", 2 + i))).collect();
    let sessions = [mk_session("s1", "kitchen", None, 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 0, None, None)], eps)];
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    let mut p = build_pack(&input, &SupportOpts { audience: Audience::Admin, ..Default::default() });
    let long_note = format!("{PLANT} {}", "n".repeat(180));
    p.add_marks(&[MarkRow { note: Some(long_note.clone()), ..row() }]);
    let mut both = 0;
    for n in 0..150 {
        p.verdict_headline = "long headline ".repeat(n);
        let text = render::render_short_text(&p);
        assert!(text.chars().count() <= 2000, "{n}: {} chars", text.chars().count());
        if text.contains("wlo1 60s") {
            assert!(text.contains(&long_note), "{n}: the incident rows cut the marks part:\n{text}");
            both += 1;
        }
    }
    assert!(both > 0, "no text held an incident row");
}
