//! Synthetic records for the tests of `vuln`.

use super::products::{ArcherModel, ProductId};
use super::records::{CnaItem, CnaVersion, CpeMatch, CveRecord, NvdConfig, NvdNode, RecordSet};
use super::types::{Channel, DeviceRef, Source, SourceStatus};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use std::collections::BTreeMap;

pub const ROUTEROS: &str = "o:mikrotik:routeros";
pub const OPENWRT: &str = "o:openwrt:openwrt";
pub const ARCHER: &str = "o:tp-link:archer_ax21_firmware";

pub fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 22, 12, 0, 0).unwrap()
}

fn device(product: ProductId, firmware: &str, channel: Option<Channel>) -> DeviceRef {
    DeviceRef { product, firmware: Some(firmware.to_string()), channel }
}

/// `7.15.3 (stable)`, or without a channel.
pub fn routeros(firmware: &str) -> DeviceRef {
    device(ProductId::Routeros, firmware, None)
}

pub fn openwrt(firmware: &str) -> DeviceRef {
    device(ProductId::Openwrt, firmware, None)
}

pub fn archer(firmware: &str) -> DeviceRef {
    device(ProductId::Archer(ArcherModel::parse("ax21").unwrap()), firmware, None)
}

/// One entry of the CPE `name`: `>=6.34 <6.49.7 @ltr` or `=7.15 +rc1`. `@` is `sw_edition`, `+` is `update`.
pub fn entry(name: &str, text: &str) -> CpeMatch {
    let mut m = CpeMatch { vulnerable: true, ..CpeMatch::default() };
    let (mut version, mut update, mut edition) = ("*", "*", "*");
    for word in text.split_whitespace() {
        if let Some(v) = word.strip_prefix(">=") {
            m.start_including = Some(v.to_string());
        } else if let Some(v) = word.strip_prefix('>') {
            m.start_excluding = Some(v.to_string());
        } else if let Some(v) = word.strip_prefix("<=") {
            m.end_including = Some(v.to_string());
        } else if let Some(v) = word.strip_prefix('<') {
            m.end_excluding = Some(v.to_string());
        } else if let Some(v) = word.strip_prefix('=') {
            version = v;
        } else if let Some(v) = word.strip_prefix('+') {
            update = v;
        } else {
            edition = word.strip_prefix('@').unwrap();
        }
    }
    m.criteria = format!("cpe:2.3:{name}:{version}:{update}:*:*:{edition}:*:*:*");
    m
}

pub fn node(entries: Vec<CpeMatch>) -> NvdNode {
    NvdNode { operator: Some("OR".to_string()), cpe_match: entries, ..NvdNode::default() }
}

/// The hardware node of an `AND` configuration, for example `h:tp-link:archer_ax21:-`.
pub fn hardware(name_and_version: &str) -> NvdNode {
    let criteria = format!("cpe:2.3:{name_and_version}:*:*:*:*:*:*:*");
    node(vec![CpeMatch { criteria, ..CpeMatch::default() }])
}

pub fn config(nodes: Vec<NvdNode>) -> NvdConfig {
    let operator = (nodes.len() > 1).then(|| "AND".to_string());
    NvdConfig { nodes, operator, ..NvdConfig::default() }
}

/// An analysed record with one node for the CPE `name`.
pub fn nvd(name: &str, entries: &[&str]) -> CveRecord {
    let node = node(entries.iter().map(|e| entry(name, e)).collect());
    nvd_of(vec![config(vec![node])])
}

pub fn nvd_of(configurations: Vec<NvdConfig>) -> CveRecord {
    CveRecord { id: "CVE-2026-0001".to_string(), status: "Analyzed".to_string(), configurations, ..CveRecord::default() }
}

/// `>=0 <7.24.2`, `=7.10` (all of the text after `=`) or `!7.24.2` (an unaffected version).
pub fn cna_version(text: &str) -> CnaVersion {
    let mut v = CnaVersion { status: "affected".to_string(), ..CnaVersion::default() };
    if let Some(exact) = text.strip_prefix('=') {
        v.version = exact.to_string();
        return v;
    }
    for word in text.split_whitespace() {
        if let Some(lower) = word.strip_prefix(">=") {
            v.version = lower.to_string();
        } else if let Some(upper) = word.strip_prefix("<=") {
            v.less_than_or_equal = Some(upper.to_string());
        } else if let Some(upper) = word.strip_prefix('<') {
            v.less_than = Some(upper.to_string());
        } else {
            v.version = word.strip_prefix('!').unwrap().to_string();
            v.status = "unaffected".to_string();
        }
    }
    v.version_type = (v.less_than.is_some() || v.less_than_or_equal.is_some()).then(|| "custom".to_string());
    v
}

pub fn cna_item(vendor: &str, product: &str, default_status: &str, versions: &[&str]) -> CnaItem {
    CnaItem {
        vendor: Some(vendor.to_string()),
        product: Some(product.to_string()),
        default_status: (!default_status.is_empty()).then(|| default_status.to_string()),
        versions: versions.iter().map(|v| cna_version(v)).collect(),
        ..CnaItem::default()
    }
}

/// A record that NVD did not analyse (E13).
pub fn cna_of(items: Vec<CnaItem>) -> CveRecord {
    CveRecord { id: "CVE-2026-0002".to_string(), status: "Awaiting Analysis".to_string(), cna: items, ..CveRecord::default() }
}

pub fn with_id(id: &str, record: CveRecord) -> CveRecord {
    CveRecord { id: id.to_string(), ..record }
}

pub fn status(source: Source, age_days: i64, received: u32, total: u32) -> SourceStatus {
    SourceStatus { source, ok: true, as_of: Some(now() - TimeDelta::days(age_days)), received, total }
}

/// The records of a complete fetch of today, with the KEV list.
pub fn fetched(device: &DeviceRef, records: Vec<CveRecord>) -> RecordSet {
    let n = u32::try_from(records.len()).unwrap();
    RecordSet {
        product: device.product.clone(),
        records,
        kev: Some(BTreeMap::new()),
        sources: vec![status(Source::NvdCpe, 0, n, n), status(Source::NvdKeyword, 0, n, n), status(Source::Kev, 0, 1, 1)],
    }
}
