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
