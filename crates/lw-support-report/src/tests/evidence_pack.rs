//! Task 0427 part b (ADR 0018 D6): the evidence bundles in the pack. `admin` gets them as written;
//! `isp` and `landlord` get a short time line, and from a log fact only its template id and time,
//! also with `--evidence`. A known string planted as the note text of a mark and as an SSID in a
//! bundle never reaches an `isp` or `landlord` pack, in any format. Placeholders only.

use super::*;
use crate::session::evidence::{BundleFile, EvidenceItem, EvidenceView, ReportNote};
use lw_model::{EvidenceBundle, EvidenceEntry};

const PLANT: &str = "PLANTED-NOTE-7f3k";
const KEY: &str = "outage-20260301T120000Z";

/// A bundle that holds the planted string where a writer must never put it (a mark note, an SSID
/// in a Wi-Fi, scan and sample line, a note text, a detail of a log fact), and one log fact.
fn bundle() -> EvidenceBundle {
    let v = serde_json::json!({
        "v": 1, "key": KEY, "kind": "outage", "generator": "linkwatch 0.13.0",
        "window": { "from": "2026-03-01T11:58:00Z", "to": "2026-03-01T12:02:00Z",
                    "onset": "2026-03-01T12:00:00Z", "end": "2026-03-01T12:01:00Z" },
        "samples": [{ "ts": "2026-03-01T12:00:00.250Z", "type": "sample", "iface": "wlo1", "state": "lan_down", "ssid": PLANT }],
        "events": [
            { "ts": "2026-03-01T12:00:01Z", "type": "mark", "mark_id": "m1", "note": PLANT },
            { "ts": "2026-03-01T12:00:02Z", "type": "note", "text": PLANT }
        ],
        "wifi": [{ "ts": "2026-03-01T12:00:00.500Z", "type": "wifi", "iface": "wlo1", "ssid": PLANT, "bssid": "ap1" }],
        "scan": [{ "ts": "2026-03-01T12:00:00.600Z", "type": "scan", "iface": "wlo1", "bss": [{ "ssid": PLANT, "bssid": "nb1" }] }],
        "log_facts": [{ "ts": "2026-03-01T12:00:04Z", "type": "log_fact", "template": "firmware_restart", "iface": "wlo1", "detail": PLANT }]
    });
    serde_json::from_value(v).unwrap()
}

fn entry() -> EvidenceEntry {
    let v = serde_json::json!({
        "key": KEY, "kind": "outage", "from": "2026-03-01T11:58:00Z", "to": "2026-03-01T12:02:00Z",
        "onset": "2026-03-01T12:00:00Z", "paths": ["wlo1"], "status": "written", "bytes": 900, "report_state": "not_made"
    });
    serde_json::from_value(v).unwrap()
}

fn view() -> EvidenceView {
    let item = EvidenceItem { entry: entry(), read: false, report: ReportNote::NotMadeYet };
    EvidenceView { item, bundle: BundleFile::Read(Box::new(bundle())) }
}

/// Every format of a pack: short text, Markdown, HTML, JSON.
fn formats(pack: &SupportPack) -> [(&'static str, String); 4] {
    [
        ("text", pack.short_text.clone()),
        ("md", render_markdown(pack)),
        ("html", render_html(pack)),
        ("json", serde_json::to_string(pack).unwrap()),
    ]
}

fn pack(audience: Audience, lang: SupportLang, lines: bool) -> SupportPack {
    let sessions = [mk_session("s1", "kitchen", None, 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 0, None, None)], vec![])];
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    let evidence = PackEvidence { lines, views: vec![view()] };
    build_pack(&input, &SupportOpts { audience, lang, evidence, ..Default::default() })
}

#[test]
fn an_isp_or_landlord_pack_holds_the_log_fact_template_and_time_and_never_the_planted_string() {
    for audience in [Audience::Isp, Audience::Landlord] {
        for lang in [SupportLang::En, SupportLang::Uk] {
            for lines in [false, true] {
                let p = pack(audience, lang, lines);
                for (format, text) in formats(&p) {
                    let at = format!("{audience:?} {lang:?} lines={lines} {format}");
                    assert!(!text.contains(PLANT), "{at}: the planted string leaked:\n{text}");
                    assert!(text.contains("firmware_restart") && text.contains("12:00:04"), "{at}: no log fact template and time:\n{text}");
                    assert!(text.contains("wlo1"), "{at}: no path:\n{text}");
                }
                let json = serde_json::to_value(&p).unwrap();
                let ev = &json["evidence"][0];
                assert!(ev.get("bundle").is_none(), "{audience:?}: a bundle in a pack that is not admin: {ev}");
                assert_eq!(ev["log_facts"][0], serde_json::json!({ "template": "firmware_restart", "ts": "2026-03-01T12:00:04Z" }));
                assert_eq!(ev["paths"][0], serde_json::json!({ "iface": "wlo1", "state": "lan_down" }));
                assert_eq!(ev.get("samples").is_some(), lines, "--evidence adds the samples: {ev}");
                assert_eq!(ev.get("events").is_some(), lines, "--evidence adds the events: {ev}");
            }
        }
    }
}

#[test]
fn with_evidence_an_isp_pack_lists_samples_and_events_by_allowed_fields_only() {
    let json = serde_json::to_value(pack(Audience::Isp, SupportLang::En, true)).unwrap();
    let ev = &json["evidence"][0];
    assert_eq!(ev["samples"], serde_json::json!([{ "ts": "2026-03-01T12:00:00.250Z", "iface": "wlo1", "state": "lan_down" }]));
    assert_eq!(
        ev["events"],
        serde_json::json!([{ "ts": "2026-03-01T12:00:01Z", "type": "mark" }, { "ts": "2026-03-01T12:00:02Z", "type": "note" }])
    );
}

#[test]
fn an_admin_pack_holds_the_bundle_as_written() {
    let p = pack(Audience::Admin, SupportLang::En, false);
    let json = serde_json::to_value(&p).unwrap();
    assert_eq!(json["evidence"][0]["bundle"], serde_json::to_value(bundle()).unwrap(), "the bundle as written");
    assert!(render_markdown(&p).contains(KEY));
}

#[test]
fn a_pack_without_bundles_has_no_evidence_section() {
    let sessions = [mk_session("s1", "kitchen", None, 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 99.0, 0, None, None)], vec![])];
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    let p = build_pack(&input, &SupportOpts::default());
    assert!(serde_json::to_value(&p).unwrap().get("evidence").is_none(), "an old pack keeps its JSON");
}
