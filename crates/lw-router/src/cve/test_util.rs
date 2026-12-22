//! Synthetic NVD and CISA answers, and a transport without a network.

use super::fetch::Transport;
use crate::vuln::products::ProductId;
use crate::vuln::records::RecordSet;
use crate::vuln::types::{Cause, CveVerdict, DeviceRef};
use crate::vuln::{assess, test_util::now};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Duration;

pub const KEY: &str = "nvd-key-0123456789";

/// An analysed RouterOS record in the shape of the NVD API: `7.10 <= v < end`. The CNA says the same.
pub fn record(id: &str, end: &str) -> Value {
    json!({
        "id": id,
        "sourceIdentifier": "cna@example.com",
        "published": "2026-03-01T10:15:00.000",
        "lastModified": "2026-03-02T10:15:00.000",
        "vulnStatus": "Analyzed",
        "cveTags": [{ "sourceIdentifier": "cna@example.com", "tags": ["disputed"] }],
        "descriptions": [{ "lang": "es", "value": "Un defecto" }, { "lang": "en", "value": "A defect" }],
        "metrics": { "cvssMetricV31": [
            { "source": "cna@example.com", "type": "Secondary", "cvssData": { "version": "3.1", "baseScore": 9.1 } },
            { "source": "nvd@nist.gov", "type": "Primary", "cvssData": { "version": "3.1", "baseScore": 7.2 } }
        ] },
        "affected": [{ "source": "cna@example.com", "affectedData": [{
            "vendor": "MikroTik", "product": "RouterOS", "defaultStatus": "unaffected", "modules": ["www"],
            "cpes": ["cpe:2.3:o:mikrotik:routeros:*:*:*:*:*:*:*:*"],
            "versions": [{ "version": "7.10", "status": "affected", "versionType": "custom", "lessThan": end }]
        }] }],
        "weaknesses": [{ "source": "nvd@nist.gov", "type": "Primary", "description": [{ "lang": "en", "value": "CWE-787" }] }],
        "configurations": [{ "operator": "OR", "negate": false, "nodes": [{ "operator": "OR", "negate": false, "cpeMatch": [{
            "vulnerable": true,
            "criteria": "cpe:2.3:o:mikrotik:routeros:*:*:*:*:*:*:*:*",
            "versionStartIncluding": "7.10",
            "versionEndExcluding": end,
            "matchCriteriaId": "00000000-0000-0000-0000-000000000000"
        }] }] }],
        "references": [{ "url": "https://example.com/advisory", "source": "cna@example.com", "tags": ["Vendor Advisory"] }]
    })
}

/// Records with the ids `CVE-2026-1000` and so on. None affects 7.20.
pub fn records(ids: std::ops::Range<u32>) -> Vec<Value> {
    ids.map(|n| record(&format!("CVE-2026-{}", 1000 + n), "7.12")).collect()
}

/// As text: a tree of 2000 records two times is slow in a test build.
pub fn page(total: u32, records: &[Value]) -> Vec<u8> {
    let vulnerabilities: Vec<String> = records.iter().map(|cve| format!("{{\"cve\":{cve}}}")).collect();
    let (count, vulnerabilities) = (records.len(), vulnerabilities.join(","));
    format!(
        r#"{{"resultsPerPage":{count},"startIndex":0,"totalResults":{total},"format":"NVD_CVE","version":"2.0",
        "timestamp":"2026-12-22T12:00:00.000","vulnerabilities":[{vulnerabilities}]}}"#
    )
    .into_bytes()
}

/// The CISA feed with these ids.
pub fn feed(ids: &[&str]) -> Vec<u8> {
    let entries: Vec<Value> = ids
        .iter()
        .map(|id| {
            json!({
                "cveID": id, "vendorProject": "Example", "product": "Multiple Routers", "vulnerabilityName": "A defect",
                "dateAdded": "2026-04-01", "shortDescription": "Text", "requiredAction": "Apply updates.", "dueDate": "2026-04-22",
                "knownRansomwareCampaignUse": "Unknown", "notes": "", "cwes": []
            })
        })
        .collect();
    json!({ "title": "CISA", "catalogVersion": "2026.12.18", "dateReleased": "2026-12-18T00:00:00Z", "count": ids.len(), "vulnerabilities": entries })
        .to_string()
        .into_bytes()
}

pub enum Reply {
    Is(u16, Vec<u8>),
    Fail(&'static str),
    /// One byte each second, without an end.
    Drip,
}

pub fn ok(body: Vec<u8>) -> Reply {
    Reply::Is(200, body)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub url: String,
    pub headers: Vec<(String, String)>,
}

/// Answers each request with a function of its URL, and keeps the requests.
pub struct Fake<F> {
    answer: F,
    sent: Mutex<Vec<Sent>>,
}

impl<F: Fn(&str) -> Reply + Sync> Fake<F> {
    pub fn new(answer: F) -> Self {
        Self { answer, sent: Mutex::new(Vec::new()) }
    }

    /// Sorted: the sources run at the same time.
    pub fn sent(&self) -> Vec<Sent> {
        let mut sent = self.sent.lock().unwrap().clone();
        sent.sort_by(|a, b| a.url.cmp(&b.url));
        sent
    }
}

impl<F: Fn(&str) -> Reply + Sync> Transport for Fake<F> {
    async fn get(&self, url: &str, headers: &[(&str, &str)], max_bytes: usize) -> anyhow::Result<(u16, Vec<u8>)> {
        let headers = headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        self.sent.lock().unwrap().push(Sent { url: url.to_string(), headers });
        match (self.answer)(url) {
            Reply::Is(code, body) => {
                anyhow::ensure!(body.len() <= max_bytes, "HTTPS response exceeded {max_bytes} bytes");
                Ok((code, body))
            }
            Reply::Fail(error) => Err(anyhow::anyhow!(error)),
            Reply::Drip => {
                let mut second = tokio::time::interval(Duration::from_secs(1));
                loop {
                    second.tick().await;
                }
            }
        }
    }
}

/// Which request a URL is: `R1`, `R2`, `R3`, and `R1+` or `R2+` for the second page.
pub fn kind(url: &str) -> &'static str {
    match (url.contains("virtualMatchString="), url.contains("keywordSearch="), url.contains("startIndex=")) {
        (true, false, false) => "R1",
        (true, false, true) => "R1+",
        (false, true, false) => "R2",
        (false, true, true) => "R2+",
        _ => "R3",
    }
}

/// A fake where both queries give `records`, and CISA lists nothing of them.
pub fn healthy(records: Vec<Value>) -> Fake<impl Fn(&str) -> Reply + Sync> {
    let total = u32::try_from(records.len()).unwrap();
    Fake::new(move |url: &str| if kind(url) == "R3" { ok(feed(&["CVE-2020-0001"])) } else { ok(page(total, &records)) })
}

/// The verdict for RouterOS 7.20, which no record of [`records`] affects.
pub fn verdict(data: &RecordSet) -> (CveVerdict, Vec<Cause>) {
    let device = DeviceRef { product: ProductId::Routeros, firmware: Some("7.20 (stable)".into()), channel: None };
    let got = assess(&device, data, now());
    (got.verdict(), got.causes)
}
