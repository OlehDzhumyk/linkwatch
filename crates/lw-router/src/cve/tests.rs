mod requests;

use super::*;

#[test]
fn sanitizes_queries() {
    assert_eq!(sanitize_token("  ACME\tGW-1200\n;drop  "), "ACME GW-1200 drop");
    assert_eq!(percent_encode("a b/c"), "a%20b%2Fc");
}

#[test]
fn parses_nvd_and_circl_with_kev_priority() {
    let mut kev = HashSet::new();
    kev.insert("CVE-2024-1111".to_string());
    let nvd = serde_json::json!({
        "vulnerabilities": [
            {
                "cve": {
                    "id": "CVE-2024-2222",
                    "published": "2024-05-01T00:00:00.000",
                    "descriptions": [{ "lang": "en", "value": "Low bug" }],
                    "metrics": { "cvssMetricV31": [{ "cvssData": { "baseScore": 9.8, "baseSeverity": "CRITICAL" } }] }
                }
            },
            {
                "cve": {
                    "id": "CVE-2024-1111",
                    "published": "2024-01-01T00:00:00.000",
                    "descriptions": [{ "lang": "en", "value": "Actively exploited bug" }],
                    "metrics": { "cvssMetricV31": [{ "cvssData": { "baseScore": 7.5, "baseSeverity": "HIGH" } }] }
                }
            }
        ]
    });
    let mut items = parse_nvd_response(&nvd, &kev);
    items.sort_by(|a, b| b.kev.cmp(&a.kev).then_with(|| b.cvss.unwrap_or(-1.0).total_cmp(&a.cvss.unwrap_or(-1.0))));
    assert_eq!(items[0].id, "CVE-2024-1111");
    assert!(items[0].kev);
    assert_eq!(items[0].severity, "high");
    assert_eq!(items[1].severity, "critical");

    let circl = serde_json::json!([{
        "cveMetadata": { "cveId": "CVE-2024-1111", "datePublished": "2024-02-02T12:00:00Z" },
        "containers": { "cna": {
            "descriptions": [{ "value": "Router RCE" }],
            "metrics": [{ "cvssV3_1": { "baseScore": 8.8 } }]
        }}
    }]);
    let citems = parse_circl_response(&circl, &kev);
    assert_eq!(citems.len(), 1);
    assert!(citems[0].kev);
    assert_eq!(citems[0].cvss, Some(8.8));
}

#[test]
fn http_body_guards_against_oversized_response() {
    let mut raw = b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n".to_vec();
    raw.extend_from_slice(&[b'a'; 100]);
    assert!(decode_http_body(&raw, 50).is_err());
    assert_eq!(decode_http_body(&raw, 100).unwrap().0, 200);
}

#[test]
fn normalizes_device_queries_and_compares_versions() {
    assert_eq!(normalize_device_query(None, "TP-Link Archer C7 Wireless Router"), (Some("tp-link".into()), "Archer C7".into()));
    assert_eq!(normalize_device_query(Some("MikroTik"), "MikroTik RB5009UG+S+IN"), (Some("MikroTik".into()), "RB5009UG+S+IN".into()));
    assert_eq!(version_lt("7.14.2", "7.15"), Some(true));
    assert_eq!(version_lt("7.15.3 (stable)", "7.15.3"), Some(false));
    assert_eq!(version_lt("7.16", "7.15.3"), Some(false));
    assert_eq!(version_lt("unknown", "1.0"), None);
}

#[test]
fn offline_cve_bundle_filters_by_model_and_firmware() {
    let d = tempfile::tempdir().unwrap();
    let bundle = serde_json::json!([
        {
            "id": "CVE-2024-9001",
            "vendor": "MikroTik",
            "model": "hAP ax2",
            "affected_below": "7.15",
            "cvss": 8.2,
            "kev": true,
            "summary": "Fixed in 7.15"
        },
        {
            "id": "CVE-2024-9002",
            "vendor": "MikroTik",
            "keywords": ["hAP ax2", "RouterOS"],
            "affected_below": "7.17",
            "cvss": 6.1,
            "kev": false,
            "summary": "Fixed in 7.17"
        }
    ]);
    std::fs::write(d.path().join("cve-bundle.json"), serde_json::to_vec(&bundle).unwrap()).unwrap();
    let kev = HashSet::new();

    // Firmware 7.14 triggers both; 7.15.2 skips 9001 and keeps 9002.
    let r1 = load_offline_bundle(d.path(), Some("MikroTik"), "hAP ax2", Some("7.14"), &kev).unwrap();
    assert_eq!(r1.len(), 2);
    let r2 = load_offline_bundle(d.path(), Some("MikroTik"), "hAP ax2", Some("7.15.2"), &kev).unwrap();
    assert_eq!(r2.len(), 1);
    assert_eq!(r2[0].id, "CVE-2024-9002");

    // Also test gzipped bundle precedence.
    use flate2::write::GzEncoder;
    use std::io::Write;
    let mut enc = GzEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(&serde_json::to_vec(&bundle).unwrap()).unwrap();
    let gz = enc.finish().unwrap();
    std::fs::write(d.path().join("cve-bundle.json.gz"), gz).unwrap();
    let r3 = load_offline_bundle(d.path(), None, "hAP ax2", Some("7.14"), &kev).unwrap();
    assert_eq!(r3.len(), 2);
}
