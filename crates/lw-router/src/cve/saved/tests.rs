use super::*;
use crate::cve::files::{Access, pack, replace_file};
use crate::vuln::limits::MAX_RECORDS;
use crate::vuln::products::ArcherModel;
use crate::vuln::records::{CveRecord, NvdConfig};
use crate::vuln::test_util::{ROUTEROS, entry, fetched, node, now, nvd, nvd_of, routeros, status, with_id};
use crate::vuln::types::{KevInfo, Source};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;

fn set() -> RecordSet {
    let record = CveRecord { summary: "A defect: \"x\" ✓".to_string(), extra: true, cvss_cna: Some(7.2), ..nvd(ROUTEROS, &["<7.12"]) };
    let kev = BTreeMap::from([("CVE-1".to_string(), KevInfo { added: Some("2026-04-01".to_string()), ..KevInfo::default() })]);
    RecordSet {
        kev: Some(kev),
        ..fetched(&routeros("7.15"), vec![with_id("CVE-2026-1000", record), with_id("CVE-2026-1001", nvd(ROUTEROS, &["<7.12"]))])
    }
}

/// A bundle file with this content.
fn bundle_of(path: &Path, content: &Value) {
    std::fs::write(path, pack(content.to_string().as_bytes()).unwrap()).unwrap();
}

/// The content of a file that this version wrote.
fn content(path: &Path) -> Value {
    let bytes = crate::cve::files::unpack(&std::fs::read(path).unwrap(), 1 << 24).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn what_is_saved_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    assert!(store.records().unwrap().is_none() && store.bundle().unwrap().is_none() && store.kev().unwrap().is_none());
    let list = KevList { as_of: now(), entries: set().kev.unwrap() };
    store.save_records(&set()).unwrap();
    store.save_kev(&list).unwrap();
    assert_eq!((store.records().unwrap(), store.kev().unwrap()), (Some(set()), Some(list)));
    let mut names: Vec<_> = std::fs::read_dir(dir.path().join("cve")).unwrap().map(|e| e.unwrap().file_name()).collect();
    names.sort();
    assert_eq!(names, ["kev.json", "records.json.gz"], "the names are fixed: no product, no model");
}

/// A bundle is one source with the date of its fetch.
#[test]
fn a_bundle_holds_the_records_and_the_date_of_the_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.json.gz");
    write_bundle(&path, &set()).unwrap();
    let got = read_bundle(&path, &set().product).unwrap();
    assert_eq!(got.sources, [status(Source::Bundle, 0, 2, 2), status(Source::Kev, 0, 1, 1)]);
    assert_eq!((got.records, got.kev), (set().records, set().kev));

    let store = Store::new(dir.path());
    std::fs::create_dir(dir.path().join("cve")).unwrap();
    std::fs::copy(&path, dir.path().join("cve").join(BUNDLE_FILE)).unwrap();
    assert_eq!(store.bundle().unwrap().unwrap().sources, got.sources);
}

#[test]
fn a_bundle_of_two_dates_has_no_date() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.json.gz");
    let mut two = set();
    two.sources[1] = status(Source::NvdKeyword, 40, 2, 2);
    write_bundle(&path, &two).unwrap();
    assert_eq!(read_bundle(&path, &two.product).unwrap().sources[0].as_of, None);
}

#[test]
fn only_a_complete_set_makes_a_bundle() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.json.gz");
    let mut cut = set();
    cut.sources[1].total = 3;
    let empty = fetched(&routeros("7.15"), vec![]);
    for incomplete in [cut, empty] {
        assert!(write_bundle(&path, &incomplete).is_err());
        assert!(!path.exists());
    }
}

/// An incomplete file of another program keeps its two sources, so the check says "incomplete".
#[test]
fn an_incomplete_bundle_stays_incomplete() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.json.gz");
    write_bundle(&path, &set()).unwrap();
    let mut cut = content(&path);
    cut["data"]["sources"][1]["total"] = json!(3);
    bundle_of(&path, &cut);
    let got = read_bundle(&path, &set().product).unwrap();
    assert!(!crate::vuln::verdict::is_complete(&got));
    assert_eq!(got.sources.len(), 3);
}

#[cfg(unix)]
#[test]
fn a_bundle_does_not_replace_a_device() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out");
    std::os::unix::fs::symlink("/dev/null", &path).unwrap();
    assert!(write_bundle(&path, &set()).is_err());
    assert!(std::fs::symlink_metadata(&path).unwrap().is_symlink());
}

/// Each file that we cannot trust gives an error, and the error holds no text of the file.
#[test]
fn a_file_that_is_not_right_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.json.gz");
    write_bundle(&path, &set()).unwrap();
    let good = content(&path);
    let changed = |pointer: &str, value: Value| {
        let mut v = good.clone();
        *v.pointer_mut(pointer).unwrap() = value;
        v
    };
    let with_field = |pointer: &str| {
        let mut v = good.clone();
        v.pointer_mut(pointer).unwrap()["Smith home"] = json!(1);
        v
    };
    let mut two_times = good.clone();
    let first = good["data"]["records"][0].clone();
    two_times["data"]["records"][1] = first;
    let cases = [
        ("a newer format", changed("/format", json!(2)), "newer"),
        ("a newer format with another content", json!({ "format": 2, "items": [] }), "newer"),
        ("format 0", changed("/format", json!(0)), "not a file"),
        ("no format", good["data"].clone(), "not a file"),
        ("a field that we do not know", with_field(""), "not readable"),
        ("a new field of the set", with_field("/data"), "not readable"),
        ("a new field of a record", with_field("/data/records/0"), "not readable"),
        ("a new field of a source", with_field("/data/sources/0"), "not readable"),
        ("a new field of a CISA entry", with_field("/data/kev/CVE-1"), "not readable"),
        ("a wrong type", changed("/data/records/0/status", json!({ "Smith home": 1 })), "not readable"),
        ("a product that is not in the table", changed("/data/product", json!({ "archer": "Smith home" })), "not readable"),
        ("an id that is not a CVE", changed("/data/records/0/id", json!("Smith home")), "not readable"),
        ("one record two times", two_times, "not readable"),
        ("an overlong text", changed("/data/records/0/status", json!("Smith home".repeat(205))), "not readable"),
        ("too many values", changed("/data/records/0/cna", json!(vec![0; 600_000])), "too many values"),
        ("another product", changed("/data/product", json!("openwrt")), "another product"),
    ];
    for (name, value, want) in cases {
        bundle_of(&path, &value);
        let error = format!("{:#}", read_bundle(&path, &set().product).unwrap_err());
        assert!(error.contains(want) && !error.contains("Smith") && !error.contains("openwrt"), "{name}: {error}");
    }
    std::fs::write(&path, good.to_string()).unwrap();
    assert!(read_bundle(&path, &set().product).is_err(), "not gzip");
    assert!(read_bundle(&dir.path().join("absent"), &set().product).is_err());
}

#[test]
fn the_bundle_of_another_model_is_another_product() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.json.gz");
    let archer = |model: &str| ProductId::Archer(ArcherModel::parse(model).unwrap());
    write_bundle(&path, &RecordSet { product: archer("ax21"), ..set() }).unwrap();
    assert!(read_bundle(&path, &archer("ax21")).is_ok());
    let error = read_bundle(&path, &archer("ax20")).unwrap_err().to_string();
    assert!(!error.contains("ax2"), "{error}");
}

/// The limit holds for the packed file and for its content.
#[test]
fn a_bundle_above_the_size_limit_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.json.gz");
    let mut large = json!({ "format": 1, "data": set() });
    large["data"]["records"][0]["summary"] = json!("x".repeat(MAX_CONTENT_BYTES));
    bundle_of(&path, &large);
    assert!(std::fs::metadata(&path).unwrap().len() < 100_000);
    assert!(read_bundle(&path, &set().product).is_err(), "a small file with a large content");
    replace_file(&path, Access::Everyone, |f| f.write_all(&vec![0; MAX_CONTENT_BYTES + 1])).unwrap();
    assert!(read_bundle(&path, &set().product).is_err(), "a large file");

    let mut set = set();
    set.records[0].summary = "x".repeat(MAX_CONTENT_BYTES);
    assert!(write_bundle(&path, &set).is_err(), "we write no file that we cannot read");
    assert!(Store::new(dir.path()).save_records(&set).is_err());
    set.records[0].summary = ",".repeat(600_000);
    assert!(write_bundle(&path, &set).is_err(), "too many values");
}

/// What the check accepts can be saved, also at its limits.
#[test]
fn records_at_the_limits_fit_into_a_file() {
    let dir = tempfile::tempdir().unwrap();
    // 4000 records of 12 parts are 48 000 of the 50 000 parts.
    let config = NvdConfig { nodes: vec![node(vec![entry(ROUTEROS, ">=7.10 <7.12"); 9])], ..NvdConfig::default() };
    let one = CveRecord { summary: "A defect, and some more words, of it.".to_string(), ..nvd_of(vec![config]) };
    let records = (0..MAX_RECORDS).map(|n| with_id(&format!("CVE-2026-{}", 10_000 + n), one.clone())).collect();
    let full = fetched(&routeros("7.20"), records);
    assert!(is_complete(&full));
    let store = Store::new(dir.path());
    store.save_records(&full).unwrap();
    assert_eq!(store.records().unwrap(), Some(full));
}
