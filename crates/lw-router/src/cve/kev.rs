//! The feed of CISA (request R3): the CVEs that are used in attacks.

use super::nvd::is_cve_id;
use crate::vuln::types::KevInfo;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The whole list, with the fields that the check shows. It is the same for each product.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct KevList {
    /// The time of the fetch.
    pub as_of: DateTime<Utc>,
    pub entries: BTreeMap<String, KevInfo>,
}

#[derive(Deserialize)]
struct RawFeed {
    count: usize,
    vulnerabilities: Vec<RawEntry>,
}

/// The other fields do not matter: this list raises a priority, and it never makes a CVE apply.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEntry {
    #[serde(rename = "cveID")]
    id: String,
    date_added: Option<String>,
    due_date: Option<String>,
    required_action: Option<String>,
}

/// The list of one answer. `None`: it is not readable, or it is not whole. A part of the list would
/// show "used in attacks: no" for a CVE that is in the other part.
pub(super) fn read_feed(body: &[u8]) -> Option<BTreeMap<String, KevInfo>> {
    let feed: RawFeed = serde_json::from_slice(body).ok()?;
    let is_whole = !feed.vulnerabilities.is_empty() && feed.vulnerabilities.len() == feed.count;
    if !is_whole || !feed.vulnerabilities.iter().all(|entry| is_cve_id(&entry.id)) {
        return None;
    }
    let info = |e: RawEntry| (e.id, KevInfo { added: e.date_added, due: e.due_date, required_action: e.required_action });
    Some(feed.vulnerabilities.into_iter().map(info).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cve::test_util::feed;

    #[test]
    fn a_whole_list_gives_its_entries() {
        let got = read_feed(&feed(&["CVE-2026-1000", "CVE-2026-1001"])).unwrap();
        let info = KevInfo {
            added: Some("2026-04-01".to_string()),
            due: Some("2026-04-22".to_string()),
            required_action: Some("Apply updates.".to_string()),
        };
        assert_eq!(got.into_iter().collect::<Vec<_>>(), [("CVE-2026-1000".to_string(), info.clone()), ("CVE-2026-1001".to_string(), info)]);
    }

    #[test]
    fn a_part_of_the_list_gives_nothing() {
        let whole = String::from_utf8(feed(&["CVE-2026-1000", "CVE-2026-1001"])).unwrap();
        let cases = [
            ("cut", whole[..whole.len() - 1].to_string()),
            ("fewer than the count", whole.replace("\"count\":2", "\"count\":3")),
            ("no count", whole.replace("\"count\":2,", "")),
            ("one id is not readable", whole.replace("CVE-2026-1001", "1001")),
            ("empty", String::from_utf8(feed(&[])).unwrap()),
        ];
        for (name, body) in cases {
            assert_ne!(body, whole, "{name}: the change has an effect");
            assert_eq!(read_feed(body.as_bytes()), None, "{name}");
        }
    }
}
