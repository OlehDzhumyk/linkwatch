//! The v1 evidence format is pinned (ADR 0018, the session format rule): `testdata/compat/evidence/`
//! holds one v1 bundle and one v1 index with every field set. A rename or a removal of a field
//! fails here; a new field is optional and a reader of these files ignores it.

use crate::model::{EVIDENCE_SCHEMA_VERSION, EvidenceBundle, EvidenceIndex, EvidenceRead, evidence_read};
use serde_json::Value;

const BUNDLE: &str = include_str!("../../../../testdata/compat/evidence/bundle-v1.json");
const INDEX: &str = include_str!("../../../../testdata/compat/evidence/index-v1.json");

/// Reads `text` as `T` and writes it again: every pinned field must come back with its value.
fn round_trip<T: serde::de::DeserializeOwned + serde::Serialize>(text: &str) -> (T, Value) {
    let EvidenceRead::Read(t) = evidence_read::<T>(text.as_bytes()) else { panic!("the pinned v1 file does not read: {text}") };
    let back = serde_json::to_value(&t).unwrap();
    let pinned: Value = serde_json::from_str(text).unwrap();
    assert_eq!(back, pinned, "a field of the pinned v1 file changed its name, its form or its value");
    (t, back)
}

#[test]
fn the_pinned_v1_bundle_and_index_read_and_write_back_the_same() {
    assert_eq!(EVIDENCE_SCHEMA_VERSION, 1, "a new format version needs new pinned files, not changed ones");
    let (b, _) = round_trip::<EvidenceBundle>(BUNDLE);
    assert_eq!((b.v, b.key.as_str(), b.window.cut.len()), (1, "outage-20260301T120000Z", 1));
    let (i, _) = round_trip::<EvidenceIndex>(INDEX);
    assert_eq!((i.v, i.entries.len()), (1, 3));
}

#[test]
fn a_higher_version_is_a_newer_format_and_an_unknown_field_is_ignored() {
    let mut v: Value = serde_json::from_str(BUNDLE).unwrap();
    v["v"] = 2.into();
    assert!(matches!(evidence_read::<EvidenceBundle>(v.to_string().as_bytes()), EvidenceRead::Newer(2)));
    let mut v: Value = serde_json::from_str(INDEX).unwrap();
    v["a_later_field"] = "x".into();
    v["entries"][0]["a_later_field"] = 1.into();
    assert!(matches!(evidence_read::<EvidenceIndex>(v.to_string().as_bytes()), EvidenceRead::Read(i) if i.entries.len() == 3));
    assert!(matches!(evidence_read::<EvidenceIndex>(b"{\"v\":1,\"entries\":7}"), EvidenceRead::Malformed));
}

/// Task 0770: a report part with a verdict of a later linkwatch loads, and no write replaces its
/// name; the other pinned index takes a write.
#[test]
fn an_index_with_a_later_verdict_is_read_and_never_written_over() {
    let tmp = tempfile::tempdir().unwrap();
    let file = super::index::dir_of(tmp.path()).join(super::index::INDEX_FILE);
    std::fs::create_dir_all(super::index::dir_of(tmp.path())).unwrap();
    std::fs::write(&file, INDEX).unwrap();
    super::index::update(tmp.path(), |i| i.entries.truncate(3)).unwrap();
    let later = INDEX.replace("wifi_problem", "from_a_later_version");
    assert_ne!(later, INDEX);
    std::fs::write(&file, &later).unwrap();
    assert!(super::index::update(tmp.path(), |i| i.entries.clear()).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), later, "the file has the bytes of the later version");
    let Ok(EvidenceRead::Read(i)) = super::read_index(tmp.path()) else { panic!("the entries are shown") };
    let verdicts: Vec<_> = i.entries.iter().filter_map(|e| e.report.as_ref()).map(|r| r.verdict).collect();
    assert_eq!((i.entries.len(), verdicts[0]), (3, crate::model::Verdict::Unknown));
}
