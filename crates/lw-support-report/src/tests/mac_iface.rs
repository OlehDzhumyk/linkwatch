//! Task 0490 (ADR 0018 D5 MAC row, rule of task 0486): a pack names a path made from a MAC
//! (`wlx<12 hex>`) by its alias (`lw_model::iface_alias`) in the incident rows, the point rows,
//! the coverage line, the evidence list and the ticket text, for every audience and format. A
//! `wlan0` path keeps its name. The index of the bundles keeps the stored name; the pack still
//! joins each listed incident to its bundle. Placeholders only.

use super::*;
use crate::analyze::Coverage;
use crate::session::evidence::{BundleFile, EvidenceItem, EvidenceView, ReportNote};
use lw_model::{EvidenceBundle, EvidenceEntry};

const MAC_NAME: &str = "wlx00c0ca123456";
/// The MAC part of `MAC_NAME`: no output may hold it.
const MAC_HEX: &str = "00c0ca123456";
const ALIAS: &str = "wifi-usb";
const READ_KEY: &str = "outage-20260301T120000Z";
const CRASH_KEY: &str = "outage-20260302T080000Z";

/// A bundle of the outage at 12:00 whose samples name the path `sample_iface`: the alias as the
/// writer of task 0486 makes it, or the stored name as an older writer made it.
fn bundle(sample_iface: &str) -> EvidenceBundle {
    let v = serde_json::json!({
        "v": 1, "key": READ_KEY, "kind": "outage", "generator": "linkwatch 0.13.0",
        "window": { "from": "2026-03-01T11:58:00Z", "to": "2026-03-01T12:02:00Z",
                    "onset": "2026-03-01T12:00:00Z", "end": "2026-03-01T12:01:00Z" },
        "samples": [{ "ts": "2026-03-01T12:00:00.250Z", "type": "sample", "iface": sample_iface, "state": "lan_down" }],
        "log_facts": [{ "ts": "2026-03-01T12:00:04Z", "type": "log_fact", "template": "firmware_restart", "iface": sample_iface }]
    });
    serde_json::from_value(v).unwrap()
}

/// An index entry `key` at `onset` whose `paths` hold the stored name (the index is no bundle).
fn entry(key: &str, onset: &str) -> EvidenceEntry {
    let t: DateTime<Utc> = onset.parse().unwrap();
    let v = serde_json::json!({
        "key": key, "kind": "outage", "from": t - Duration::minutes(2), "to": t + Duration::minutes(2),
        "onset": t, "paths": [MAC_NAME], "status": "written", "bytes": 900, "report_state": "not_made"
    });
    serde_json::from_value(v).unwrap()
}

fn view(entry: EvidenceEntry, bundle: BundleFile) -> EvidenceView {
    EvidenceView { item: EvidenceItem { entry, read: false, report: ReportNote::NotMadeYet }, bundle }
}

/// A read bundle (samples name `sample_iface`) and a crash bundle that is missing: both index
/// entries hold the stored name.
fn views(sample_iface: &str) -> Vec<EvidenceView> {
    vec![
        view(entry(READ_KEY, "2026-03-01T12:00:00Z"), BundleFile::Read(Box::new(bundle(sample_iface)))),
        view(entry(CRASH_KEY, "2026-03-02T08:00:00Z"), BundleFile::Missing),
    ]
}

fn outage(iface: &str, at: &str) -> Episode {
    mk_ep(iface, IfaceRole::Wifi, at.parse().unwrap(), 60, PathState::LanDown, Verdict::WifiProblem, IncidentOrigin::Network, false)
}

/// One session, two Wi-Fi paths: the MAC-form one (the weakest, with a coverage note: the point
/// row names it) and `wlan0`. Two outages of the MAC-form path (the two bundles), one of `wlan0`.
fn session() -> [SessionResult; 1] {
    let mut mac = mk_iface(MAC_NAME, IfaceRole::Wifi, 97.0, 2, Some(-60.0), Some(20.0));
    mac.coverage = Coverage { span_s: 28_800, measured_s: 27_000, no_link_s: 1_800, ..Default::default() };
    let wlan = mk_iface("wlan0", IfaceRole::Wifi, 99.0, 1, Some(-55.0), Some(10.0));
    let eps =
        vec![outage(MAC_NAME, "2026-03-01T12:00:00Z"), outage(MAC_NAME, "2026-03-02T08:00:00Z"), outage("wlan0", "2026-03-03T08:00:00Z")];
    [mk_session("m1", "kitchen", None, 8.0, vec![mac, wlan], eps)]
}

fn pack(audience: Audience, lang: SupportLang, lines: bool, sample_iface: &str) -> SupportPack {
    let sessions = session();
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
    let evidence = PackEvidence { lines, views: views(sample_iface) };
    build_pack(&input, &SupportOpts { audience, lang, evidence, ..Default::default() })
}

fn formats(p: &SupportPack) -> [(&'static str, String); 4] {
    [("text", p.short_text.clone()), ("md", render_markdown(p)), ("html", render_html(p)), ("json", serde_json::to_string(p).unwrap())]
}

#[test]
fn a_pack_names_a_mac_form_path_by_its_alias_in_every_audience_and_format() {
    for audience in AUDIENCES {
        for lang in [SupportLang::En, SupportLang::Uk] {
            for lines in [false, true] {
                let p = pack(audience, lang, lines, ALIAS);
                let at = format!("{audience:?} {lang:?} lines={lines}");
                for (format, out) in formats(&p) {
                    assert!(!out.to_ascii_lowercase().contains(MAC_HEX), "{at} {format}: the MAC is in the pack:\n{out}");
                    assert!(out.contains(ALIAS) && out.contains("wlan0"), "{at} {format}: no alias or no wlan0:\n{out}");
                }
                let paths = |e: &SupportEvidence| e.paths.iter().map(|x| x.iface.clone()).collect::<Vec<_>>();
                let ev: Vec<(&str, Vec<String>)> = p.evidence.iter().flatten().map(|e| (e.key.as_str(), paths(e))).collect();
                assert_eq!(ev, [(READ_KEY, vec![ALIAS.to_owned()]), (CRASH_KEY, vec![ALIAS.to_owned()])], "{at}: the join or the paths");
                let rows: Vec<&str> = p.incidents.iter().map(|r| r.iface.as_str()).collect();
                assert_eq!(rows, ["wlan0", ALIAS, ALIAS], "{at}: incident rows");
                assert_eq!(p.points.iter().map(|r| r.iface.as_str()).collect::<Vec<_>>(), [ALIAS], "{at}: point row");
                assert!(p.points[0].coverage.is_some(), "{at}: the coverage line of the point is gone");
            }
        }
    }
}

/// A bundle of an older writer names the path by its stored name in its samples. A pack that
/// copies the samples (`--evidence`, not `admin`: that one gets the bundle as written) names the
/// path by its alias.
#[test]
fn an_isp_or_landlord_pack_names_the_path_of_an_older_bundle_by_its_alias() {
    for audience in [Audience::Isp, Audience::Landlord] {
        let p = pack(audience, SupportLang::En, true, MAC_NAME);
        for (format, out) in formats(&p) {
            assert!(!out.to_ascii_lowercase().contains(MAC_HEX), "{audience:?} {format}: the MAC is in the pack:\n{out}");
        }
        let samples = p.evidence.iter().flatten().flat_map(|e| e.samples.iter().flatten()).map(|s| s.iface.as_str());
        assert_eq!(samples.collect::<Vec<_>>(), [ALIAS], "{audience:?}");
    }
}
