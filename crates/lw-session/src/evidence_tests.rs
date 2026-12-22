//! Task 0427a: the evidence loader (ADR 0018 D2 rule 5, D6). The pinned v1 files of the store are
//! the session data.

use super::*;
use crate::model::Stream;
use chrono::NaiveDate;
use std::io::Write;

const BUNDLE: &str = include_str!("../../../testdata/compat/evidence/bundle-v1.json");
const INDEX: &str = include_str!("../../../testdata/compat/evidence/index-v1.json");
const KEY: &str = "outage-20260301T120000Z";

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()
}

/// A session dir with the pinned index, the pinned bundle and a samples file of the match day.
fn session(index: &str, bundle: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let ev = d.path().join("evidence");
    std::fs::create_dir_all(&ev).unwrap();
    std::fs::write(ev.join("index.json"), index).unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(bundle.as_bytes()).unwrap();
    std::fs::write(ev.join(format!("{KEY}.json.gz")), gz.finish().unwrap()).unwrap();
    std::fs::write(d.path().join(store::stream_file_name(Stream::Samples, day())), "").unwrap();
    d
}

fn notes(dir: &Path) -> Vec<(String, ReportNote)> {
    let EvidenceList::Read(items) = list(dir).unwrap() else { panic!("the v1 index reads") };
    items.into_iter().map(|i| (i.entry.key, i.report)).collect()
}

#[test]
fn the_report_note_is_derived_from_the_state_and_the_day_files() {
    let d = session(INDEX, BUNDLE);
    let want = |second: ReportNote| {
        vec![(KEY.to_owned(), ReportNote::Made), (format!("{KEY}-2"), second), ("mark-20260301T130000Z".to_owned(), ReportNote::NoIncident)]
    };
    assert_eq!(notes(d.path()), want(ReportNote::NotMadeYet), "a day file of the match day is there");
    std::fs::remove_file(d.path().join(store::stream_file_name(Stream::Samples, day()))).unwrap();
    assert_eq!(notes(d.path()), want(ReportNote::NotSummarized), "no day file left: not summarized");
    assert_eq!(ReportNote::NotSummarized.text(), "the report part was not made while the data of the day was kept");
}

#[test]
fn one_bundle_reads_with_its_entry_and_its_read_mark() {
    let d = session(INDEX, BUNDLE);
    let v = one(d.path(), KEY).unwrap().unwrap();
    let BundleFile::Read(b) = &v.bundle else { panic!("the v1 bundle reads: {:?}", v.bundle) };
    assert_eq!((b.key.as_str(), v.item.entry.bytes, v.item.read), (KEY, Some(4096), false));
    store::evidence::mark_read(d.path(), KEY).unwrap();
    assert!(one(d.path(), KEY).unwrap().unwrap().item.read);
    assert_eq!(one(d.path(), &format!("{KEY}-2")).unwrap().unwrap().bundle, BundleFile::Missing, "not_written: no file");
    assert_eq!(one(d.path(), "outage-19990101T000000Z").unwrap(), None);
    assert_eq!(one(d.path(), "../../etc/passwd").unwrap(), None, "a key never names another file");
    assert!(store::evidence::mark_read(d.path(), "../x").is_err());
}

#[test]
fn a_higher_version_is_a_newer_bundle_format() {
    let d = session(&INDEX.replacen("\"v\": 1", "\"v\": 2", 1), BUNDLE);
    assert_eq!(list(d.path()).unwrap(), EvidenceList::Newer(2));
    let d = session(INDEX, &BUNDLE.replacen("\"v\": 1", "\"v\": 3", 1));
    assert_eq!(one(d.path(), KEY).unwrap().unwrap().bundle, BundleFile::Newer(3));
    assert_eq!(NEWER_FORMAT, "newer bundle format");
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(list(empty.path()).unwrap(), EvidenceList::Read(Vec::new()), "no evidence dir: no entry");
}

/// Task 0427 part b: the layer per path counts the bad states from onset to end; samples one each,
/// an aggregate its `not_ok_ticks`.
#[test]
fn the_layer_of_a_path_is_its_most_frequent_bad_state() {
    let mut b: EvidenceBundle = serde_json::from_str(BUNDLE).unwrap();
    let layers = |b: &EvidenceBundle, paths: &[&str]| -> Vec<(String, Option<&'static str>)> {
        let paths: Vec<String> = paths.iter().map(|p| (*p).to_owned()).collect();
        path_layers(b, &paths).into_iter().map(|l| (l.iface, l.state.map(crate::model::PathState::as_str))).collect()
    };
    assert_eq!(layers(&b, &["wlo1", "eth0"]), vec![("wlo1".into(), Some("lan_down")), ("eth0".into(), None)]);
    let sample = |iface: &str, state: &str, ts: &str| serde_json::json!({ "ts": ts, "type": "sample", "iface": iface, "state": state });
    b.samples = vec![
        sample("eth0", "wan_down", "2026-03-01T12:00:01Z"),
        sample("eth0", "ok", "2026-03-01T12:00:02Z"),
        sample("eth0", "dns_down", "2026-03-01T11:59:00Z"),
        sample("eth0", "dns_down", "2026-03-01T11:59:01Z"),
    ];
    assert_eq!(
        layers(&b, &[]),
        vec![("eth0".into(), Some("wan_down")), ("wlo1".into(), Some("lan_down"))],
        "states before the onset do not count; a path not in the entry follows by name"
    );
}

#[test]
fn views_read_every_entry_once_and_the_json_has_codes() {
    let d = session(INDEX, BUNDLE);
    let vs = views(d.path()).unwrap();
    let states: Vec<&str> = vs.iter().map(|v| if matches!(v.bundle, BundleFile::Read(_)) { "read" } else { "missing" }).collect();
    assert_eq!(states, ["read", "missing", "missing"]);
    let body = serde_json::to_value(EvidenceViewBody::of(&vs[0])).unwrap();
    assert_eq!((body["bundle_state"].as_str(), body["entry"]["report_note"].as_str()), (Some("read"), Some("made")));
    assert_eq!(body["layers"][0], serde_json::json!({ "iface": "wlo1", "state": "lan_down" }));
    assert_eq!(body["bundle"]["key"], KEY, "the bundle as written");
    let failed = serde_json::to_value(EvidenceEntryBody::of(&vs[1].item)).unwrap();
    assert_eq!((failed["status"].as_str(), failed["reason"].as_str()), (Some("not_written"), Some("daily_limit")));
}

/// ADR 0018 D1 rule 3 and D6 rule 2: a CLI never makes the dirs; the service may; a view with no
/// bundle that was read is not marked.
#[test]
fn the_read_mark_needs_a_read_bundle_and_the_dirs() {
    let d = session(INDEX, BUNDLE);
    let vs = views(d.path()).unwrap();
    assert_eq!(mark_read(d.path(), &vs[0], false).unwrap(), Marked::NoDir, "no read/ dir: a CLI writes nothing");
    assert!(!d.path().join("evidence/read").exists());
    assert_eq!(mark_read(d.path(), &vs[1], true).unwrap(), Marked::NoBundle);
    assert_eq!(mark_read(d.path(), &vs[0], true).unwrap(), Marked::Written, "the service makes the dirs");
    assert_eq!(mark_read(d.path(), &vs[0], false).unwrap(), Marked::Written, "with the dirs there a CLI marks too");
    assert!(store::evidence::is_read(d.path(), KEY));
}

/// Review 0427b r1 f3: one bundle that cannot be opened (a link to itself) does not fail the list of
/// the pack; it is skipped as malformed and the other bundles read. Unix: it makes a symlink, which
/// needs a special right on Windows.
#[cfg(unix)]
#[test]
fn one_bundle_that_cannot_be_opened_is_skipped_not_an_error() {
    let d = session(INDEX, BUNDLE);
    let bad = d.path().join("evidence").join(format!("{KEY}-2.json.gz"));
    std::os::unix::fs::symlink(&bad, &bad).unwrap();
    let vs = views(d.path()).expect("one bad file fails the list");
    let state = |k: &str| vs.iter().find(|v| v.item.entry.key == k).map(|v| matches!(v.bundle, BundleFile::Read(_)));
    assert_eq!((state(KEY), state(&format!("{KEY}-2"))), (Some(true), Some(false)));
    let v = one(d.path(), &format!("{KEY}-2")).expect("one bad file fails the read").unwrap();
    assert_eq!(v.bundle, BundleFile::Malformed);
}
