use super::*;
use crate::cve::test_util::{page, record, records, verdict};
use crate::vuln::records::{CnaItem, CnaVersion, CpeMatch, NvdConfig, NvdNode};
use crate::vuln::test_util::{fetched, routeros};
use crate::vuln::types::{CveVerdict, KevInfo};
use serde_json::{Value, json};

fn read_one(record: &Value) -> Option<CveRecord> {
    let page = Page::read(&page(1, std::slice::from_ref(record))).unwrap();
    assert_eq!(page.total, 1);
    page.records.into_iter().next()
}

/// `record` with one change at the JSON pointer of an object.
fn with(mut record: Value, pointer: &str, key: &str, value: Value) -> Value {
    record.pointer_mut(pointer).unwrap()[key] = value;
    record
}

fn text(s: &str) -> Option<String> {
    Some(s.to_string())
}

#[test]
fn each_field_that_a_rule_reads_arrives() {
    let mut json = record("CVE-2026-1000", "7.12");
    json["cisaExploitAdd"] = json!("2026-04-01");
    json["cisaActionDue"] = json!("2026-04-22");
    json["cisaRequiredAction"] = json!("Apply updates.");
    json["cisaVulnerabilityName"] = json!("A defect");
    let cpe = "cpe:2.3:o:mikrotik:routeros:*:*:*:*:*:*:*:*";
    let entry = CpeMatch {
        vulnerable: true,
        criteria: cpe.to_string(),
        start_including: text("7.10"),
        end_excluding: text("7.12"),
        ..CpeMatch::default()
    };
    let node = NvdNode { operator: text("OR"), negate: Some(false), cpe_match: vec![entry], extra: false };
    let version = CnaVersion {
        version: "7.10".to_string(),
        status: "affected".to_string(),
        version_type: text("custom"),
        less_than: text("7.12"),
        ..CnaVersion::default()
    };
    let want = CveRecord {
        id: "CVE-2026-1000".to_string(),
        status: "Analyzed".to_string(),
        summary: "A defect".to_string(),
        published: text("2026-03-01"),
        cvss_nvd_primary: Some(7.2),
        cvss_cna: Some(9.1),
        kev: Some(KevInfo { added: text("2026-04-01"), due: text("2026-04-22"), required_action: text("Apply updates.") }),
        configurations: vec![NvdConfig { nodes: vec![node], operator: text("OR"), negate: Some(false), extra: false }],
        cna: vec![CnaItem {
            vendor: text("MikroTik"),
            product: text("RouterOS"),
            default_status: text("unaffected"),
            versions: vec![version],
            cpes: vec![cpe.to_string()],
            extra: false,
        }],
        extra: false,
    };
    assert_eq!(read_one(&json), Some(want));

    let entry = "/configurations/0/nodes/0/cpeMatch/0";
    let bounds = [("versionStartExcluding", "7.9"), ("versionEndIncluding", "7.11")];
    let other_ends = bounds.into_iter().fold(json, |j, (key, v)| with(j, entry, key, json!(v)));
    let other_ends = with(other_ends, "/affected/0/affectedData/0/versions/0", "lessThanOrEqual", json!("7.11"));
    let got = read_one(&other_ends).unwrap();
    let entry = &got.configurations[0].nodes[0].cpe_match[0];
    assert_eq!((entry.start_excluding.as_deref(), entry.end_including.as_deref()), (Some("7.9"), Some("7.11")));
    assert_eq!(got.cna[0].versions[0].less_than_or_equal.as_deref(), Some("7.11"));
}

/// The pointers of all objects in `value`.
fn objects(value: &Value, at: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            out.push(at.to_string());
            map.iter().for_each(|(key, v)| objects(v, &format!("{at}/{key}"), out));
        }
        Value::Array(list) => list.iter().enumerate().for_each(|(i, v)| objects(v, &format!("{at}/{i}"), out)),
        _ => {}
    }
}

fn is_green(record: &Value) -> bool {
    let read = Page::read(&page(1, std::slice::from_ref(record))).unwrap().records;
    verdict(&fetched(&routeros("7.20 (stable)"), read)).0 == CveVerdict::NoKnownAffecting
}

/// A new field in any part that a rule reads stops the proof: in a record that NVD analysed, and in
/// one that only the CNA describes.
#[test]
fn an_unknown_field_never_leaves_a_green_result() {
    // Text, scores and links: no rule reads them, and they state no version range.
    const NOT_READ_BY_A_RULE: [&str; 5] = ["/metrics", "/weaknesses", "/references", "/descriptions", "/cveTags"];
    let analysed = record("CVE-2026-1000", "7.12");
    let mut only_cna = analysed.clone();
    only_cna.as_object_mut().unwrap().remove("configurations");
    for (name, record, parts) in [("NVD", analysed, 7), ("CNA", only_cna, 4)] {
        assert!(is_green(&record), "{name}: the record proves \"not affected\"");
        let mut pointers = Vec::new();
        objects(&record, "", &mut pointers);
        pointers.retain(|p| !NOT_READ_BY_A_RULE.iter().any(|part| p.starts_with(part)));
        assert_eq!(pointers.len(), parts, "{name}: {pointers:?}");
        for pointer in pointers {
            // With an NVD range, a CNA item that is not read does not stop the proof (spec §4.4). Its mark must be there.
            let changed = with(record.clone(), &pointer, "aNewField", json!(null));
            let marked = format!("{:?}", read_one(&changed)).contains("extra: true");
            assert!(marked, "{name}: a new field at {pointer:?} has no mark");
            assert!(
                !is_green(&changed) || (name == "NVD" && pointer.contains("affectedData/")),
                "{name}: green with a new field at {pointer:?}"
            );
        }
    }
}

#[test]
fn a_field_beside_the_record_is_a_mark_too() {
    let body = json!({ "totalResults": 1, "vulnerabilities": [{ "cve": record("CVE-2026-1000", "7.12"), "partial": true }] });
    assert!(Page::read(body.to_string().as_bytes()).unwrap().records[0].extra);
}

/// These fields are known, and no rule reads them.
#[test]
fn a_known_field_without_a_rule_is_no_mark() {
    let mut json = record("CVE-2026-1000", "7.12");
    for key in ["evaluatorComment", "evaluatorSolution", "evaluatorImpact", "cisaVulnerabilityName"] {
        json[key] = json!("text");
    }
    json["vendorComments"] = json!([{ "organization": "Example", "comment": "text", "lastModified": "2026-03-02T10:15:00.000" }]);
    assert!(is_green(&json));
}

/// A record that is not readable is counted as an entry, and it does not hide the others.
#[test]
fn an_unreadable_record_is_left_out() {
    let good = record("CVE-2026-1000", "7.12");
    let entry = "/configurations/0/nodes/0/cpeMatch/0";
    let item = "/affected/0/affectedData/0";
    let bad = [
        ("no id", with(good.clone(), "", "id", json!(null))),
        ("another id", with(good.clone(), "", "id", json!("GHSA-0000"))),
        ("an id with text", with(good.clone(), "", "id", json!("CVE-2026-1000<b>"))),
        ("a number as a bound", with(good.clone(), entry, "versionEndExcluding", json!(7.12))),
        ("a text as a flag", with(good.clone(), entry, "vulnerable", json!("true"))),
        ("negate is a text", with(good.clone(), "/configurations/0", "negate", json!("true"))),
        ("configurations is an object", with(good.clone(), "", "configurations", json!({}))),
        ("configurations is null", with(good.clone(), "", "configurations", json!(null))),
        ("versions is a text", with(good.clone(), item, "versions", json!("7.10"))),
        ("a status is a list", with(good.clone(), "/affected/0/affectedData/0/versions/0", "status", json!(["affected"]))),
        ("not an object", json!("CVE-2026-1001")),
    ];
    for (name, bad) in bad {
        let page = Page::read(&page(2, &[bad, good.clone()])).unwrap();
        let ids: Vec<_> = page.records.iter().map(|r| r.id.as_str()).collect();
        assert_eq!((page.total, page.entries, ids), (2, 2, vec!["CVE-2026-1000"]), "{name}");
    }
}

/// Real texts are far shorter. A longer one costs time for each version that the check tries.
#[test]
fn a_record_with_an_overlong_text_is_unreadable() {
    let entry = "/configurations/0/nodes/0/cpeMatch/0";
    let version = "/affected/0/affectedData/0/versions/0";
    let item = "/affected/0/affectedData/0";
    let fields = [
        ("", "vulnStatus"),
        ("/configurations/0", "operator"),
        ("/configurations/0/nodes/0", "operator"),
        (entry, "criteria"),
        (entry, "versionStartIncluding"),
        (entry, "versionStartExcluding"),
        (entry, "versionEndIncluding"),
        (entry, "versionEndExcluding"),
        (item, "vendor"),
        (item, "product"),
        (item, "defaultStatus"),
        (version, "version"),
        (version, "status"),
        (version, "versionType"),
        (version, "lessThan"),
        (version, "lessThanOrEqual"),
    ];
    let is_read = |pointer: &str, key: &str, value: Value| read_one(&with(record("CVE-2026-1000", "7.12"), pointer, key, value)).is_some();
    for (pointer, key) in fields {
        assert!(is_read(pointer, key, json!("7".repeat(2048))), "{pointer} {key}");
        assert!(!is_read(pointer, key, json!("7".repeat(2049))), "{pointer} {key}");
    }
    assert!(!is_read(item, "cpes", json!(["7", "7".repeat(2049)])));
    assert!(!is_read("", "id", json!(format!("CVE-2026-{}", "7".repeat(2040)))));
    assert!(is_read("", "descriptions", json!([{ "lang": "en", "value": "7".repeat(5000) }])), "no rule reads the summary");
}

/// serde_json gives this key of an object a meaning when it reads a `Value`: it takes the text, and it
/// parses it again. So the text went around the limits of the entry.
#[test]
fn the_text_of_a_private_key_is_not_parsed() {
    let score = |record: CveRecord| record.cvss_nvd_primary.or(record.cvss_cna);
    let mut good = record("CVE-2026-1000", "7.12");
    // Only the score of NVD is left, so no other score can take its place.
    good["metrics"]["cvssMetricV31"][0] = json!({});
    assert_eq!(read_entry(&json!({ "cve": good }).to_string()).and_then(score), Some(7.2));
    for pointer in [
        "/metrics",
        "/metrics/cvssMetricV31",
        "/metrics/cvssMetricV31/1",
        "/metrics/cvssMetricV31/1/cvssData",
        "/metrics/cvssMetricV31/1/cvssData/baseScore",
    ] {
        for levels in 1..=3 {
            let mut hostile = good.clone();
            let part = hostile.pointer_mut(pointer).unwrap();
            for _ in 0..levels {
                *part = json!({ "$serde_json::private::RawValue": part.to_string() });
            }
            let entry = json!({ "cve": hostile }).to_string();
            for entry in [entry.replace("$serde", "\\u0024serde"), entry] {
                assert_eq!(read_entry(&entry).and_then(score), None, "{levels} levels at {pointer}");
            }
            let page = Page::read(&page(1, &[hostile]));
            assert_eq!(page.and_then(|page| page.records.into_iter().find_map(score)), None, "a page, {levels} levels at {pointer}");
        }
    }
}

/// The memory of the service has a limit, so a hostile list must not become many values.
#[test]
fn a_list_that_costs_much_memory_is_not_read() {
    let list = |entry: &str, count: usize| format!(r#"{{"totalResults":1,"vulnerabilities":[{}]}}"#, vec![entry; count].join(","));
    let read = |body: String| Page::read(body.as_bytes()).map(|page| (page.entries, page.records.len()));
    assert_eq!(read(list("0", 2000)), Some((2000, 0)));
    assert_eq!(read(list("0", 2001)), None, "NVD gives no page with more entries");

    // An empty object has three bytes, and it needs much more in memory.
    let empty = |count: usize| format!(r#"{{"cve":{{"id":"CVE-2026-1000","configurations":[{}]}}}}"#, vec!["{}"; count].join(","));
    assert_eq!(read(list(&empty(24_990), 1)), Some((1, 1)));
    assert_eq!(read(list(&empty(25_000), 1)), Some((1, 0)), "one entry with too many values");
    // The record that does not fit is an unreadable one, and the others stay found.
    assert_eq!(read(list(&empty(24_990), 3)), Some((3, 2)), "too many parts in one page");
}

#[test]
fn a_body_that_is_not_a_whole_answer_gives_nothing() {
    let whole = page(2, &records(0..2));
    assert!(Page::read(&whole).is_some());
    let cut = &whole[..whole.len() - 1];
    for body in [cut, b"", b"[]", b"{}", b"<html></html>", br#"{"totalResults":0}"#, br#"{"totalResults":-1,"vulnerabilities":[]}"#] {
        assert!(Page::read(body).is_none(), "{:?}", String::from_utf8_lossy(&body[..body.len().min(40)]));
    }
}

#[test]
fn the_score_of_nvd_and_the_score_of_another_source() {
    let metric = |source: &str, kind: &str, score: Value| json!({ "source": source, "type": kind, "cvssData": { "baseScore": score } });
    let nvd = |score: f32| metric("nvd@nist.gov", "Primary", json!(score));
    let cna = |score: f32| metric("cna@example.com", "Secondary", json!(score));
    let cases = [
        ("none", json!({}), (None, None)),
        ("only a CNA", json!({ "cvssMetricV31": [cna(9.5)] }), (None, Some(9.5))),
        // A CNA can have the type Primary. It is still not the score of NVD.
        ("a primary CNA", json!({ "cvssMetricV31": [metric("cna@example.com", "Primary", json!(9.5))] }), (None, Some(9.5))),
        (
            "the newest version",
            json!({ "cvssMetricV2": [nvd(5.0)], "cvssMetricV31": [nvd(7.5)], "cvssMetricV40": [cna(8.5)] }),
            (Some(7.5), Some(8.5)),
        ),
        ("an old record", json!({ "cvssMetricV2": [nvd(5.0)] }), (Some(5.0), None)),
        ("metrics is a list", json!([cna(9.5)]), (None, None)),
        ("metrics is null", json!(null), (None, None)),
        ("a list is a text", json!({ "cvssMetricV31": "high", "cvssMetricV30": [cna(8.0)] }), (None, Some(8.0))),
        ("a metric is a number", json!({ "cvssMetricV31": [7, cna(8.0)] }), (None, Some(8.0))),
        ("cvssData is a number", json!({ "cvssMetricV31": [{ "cvssData": 7 }, cna(8.0)] }), (None, Some(8.0))),
        ("a whole number", json!({ "cvssMetricV31": [metric("nvd@nist.gov", "Primary", json!(7))] }), (Some(7.0), None)),
        (
            "the source is a number",
            json!({ "cvssMetricV31": [{ "source": 7, "type": "Primary", "cvssData": { "baseScore": 8.0 } }] }),
            (None, Some(8.0)),
        ),
        (
            "the type is null",
            json!({ "cvssMetricV31": [{ "source": "nvd@nist.gov", "type": null, "cvssData": { "baseScore": 8.0 } }] }),
            (None, None),
        ),
        ("not a score", json!({ "cvssMetricV31": [metric("nvd@nist.gov", "Primary", json!("high")), nvd(11.0), nvd(-1.0)] }), (None, None)),
    ];
    for (name, metrics, want) in cases {
        let got = read_one(&with(record("CVE-2026-1000", "7.12"), "", "metrics", metrics)).unwrap();
        assert_eq!((got.cvss_nvd_primary, got.cvss_cna), want, "{name}");
    }
}
