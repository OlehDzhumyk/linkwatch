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
