//! The change test of spec §4.4: each record that proves "not affected", with one thing changed,
//! must not prove it any more.

use super::*;
use crate::vuln::records::{CnaVersion, CpeMatch, NvdConfig};

type Change<T> = (&'static str, fn(&mut T));

const PRE_RELEASES: [&str; 3] = ["alpha1", "beta5", "rc3"];

/// `criteria` with the field `index` replaced (3 is the vendor, 5 is the version).
fn set_field(m: &mut CpeMatch, index: usize, value: &str) {
    let mut fields: Vec<&str> = m.criteria.split(':').collect();
    fields[index] = value;
    m.criteria = fields.join(":");
}

fn upper(m: &CpeMatch) -> String {
    m.end_excluding.clone().or_else(|| m.end_including.clone()).unwrap()
}

/// Changes of one entry that names our CPE.
const OUR_ENTRY: [Change<CpeMatch>; 26] = [
    ("part", |m| set_field(m, 2, "a")),
    ("product", |m| set_field(m, 4, "luci")),
    ("product *", |m| set_field(m, 4, "*")),
    ("version", |m| set_field(m, 5, "x")),
    ("version -", |m| set_field(m, 5, "-")),
    ("version, escaped", |m| set_field(m, 5, "\\*")),
    ("update", |m| set_field(m, 6, "x")),
    ("update -", |m| set_field(m, 6, "-")),
    ("edition", |m| set_field(m, 7, "x")),
    ("language", |m| set_field(m, 8, "x")),
    ("sw_edition", |m| set_field(m, 9, "enterprise")),
    ("target_sw", |m| set_field(m, 10, "x")),
    ("target_hw", |m| set_field(m, 11, "x")),
    ("other", |m| set_field(m, 12, "x")),
    ("one more field", |m| m.criteria.push_str(":x")),
    ("vulnerable", |m| m.vulnerable = false),
    ("no upper bound", |m| (m.end_excluding, m.end_including) = (None, None)),
    ("an upper bound that does not parse", |m| (m.end_excluding, m.end_including) = (Some("7.x".into()), None)),
    ("two upper bounds", |m| (m.end_excluding, m.end_including) = (Some(upper(m)), Some(upper(m)))),
    ("a lower bound that does not parse", |m| (m.start_excluding, m.start_including) = (None, Some("0".into()))),
    ("two lower bounds", |m| (m.start_excluding, m.start_including) = (Some("10.10.1".into()), Some("10.10.1".into()))),
    ("inverted", |m| (m.start_excluding, m.start_including) = (None, Some("99.12.1".into()))),
    ("empty", |m| {
        let end = upper(m);
        (m.start_including, m.start_excluding, m.end_including, m.end_excluding) = (Some(end.clone()), None, None, Some(end));
    }),
    ("empty, the other end", |m| {
        let end = upper(m);
        (m.start_including, m.start_excluding, m.end_including, m.end_excluding) = (None, Some(end.clone()), Some(end), None);
    }),
    ("an exact version", |m| {
        let end = upper(m);
        (m.start_including, m.start_excluding, m.end_including, m.end_excluding) = (None, None, None, None);
        set_field(m, 5, &end);
    }),
    ("an exact version and a bound", |m| set_field(m, 5, "1.12.1")),
];

const NODE: [Change<NvdNode>; 5] = [
    ("node: extra", |n| n.extra = true),
    ("node: no operator", |n| n.operator = None),
    ("node: AND", |n| n.operator = Some("AND".into())),
    ("node: negate", |n| n.negate = Some(true)),
    ("node: an entry that is no CPE", |n| n.cpe_match.push(CpeMatch { criteria: "cpe:/o:x".into(), ..CpeMatch::default() })),
];

const CONFIG: [Change<NvdConfig>; 6] = [
    ("config: extra", |c| c.extra = true),
    ("config: XOR", |c| c.operator = Some("XOR".into())),
    ("config: negate", |c| c.negate = Some(true)),
    ("config: no nodes", |c| c.nodes.clear()),
    ("config: our node two times", |c| {
        c.nodes.push(c.nodes[0].clone());
        c.operator = Some("AND".into());
    }),
    ("config: OR of two nodes", |c| {
        c.nodes.push(hardware("h:example:box:-"));
        c.operator = Some("OR".into());
    }),
];

const RECORD: [Change<CveRecord>; 6] = [
    ("record: extra", |r| r.extra = true),
    ("record: status", |r| r.status = "Undergoing Analysis".into()),
    ("record: LuCI of our vendor", |r| {
        let vendor = r.configurations[0].nodes[0].cpe_match[0].criteria.split(':').nth(3).unwrap().to_string();
        r.configurations.push(config(vec![node(vec![entry(&format!("a:{vendor}:luci"), "<1.0.0")])]));
    }),
    ("record: our vendor in capitals", |r| {
        let vendor = r.configurations[0].nodes[0].cpe_match[0].criteria.split(':').nth(3).unwrap().to_uppercase();
        r.configurations.push(config(vec![node(vec![entry(&format!("a:{vendor}:luci"), "<1.0.0")])]));
    }),
    ("record: each vendor", |r| r.configurations.push(config(vec![node(vec![entry("o:*:routeros", "<1.0.0")])]))),
    ("record: a text that is no CPE", |r| {
        let no_cpe = CpeMatch { criteria: "routeros".into(), vulnerable: true, ..CpeMatch::default() };
        r.configurations.push(config(vec![node(vec![no_cpe])]));
    }),
];

const VERSION: [Change<CnaVersion>; 3] = [
    ("version: extra (changes)", |v| v.extra = true),
    ("version: status", |v| v.status = "unknown".into()),
    ("version: type", |v| v.version_type = Some("git".into())),
];

const AFFECTED_VERSION: [Change<CnaVersion>; 8] = [
    ("version: no type", |v| v.version_type = None),
    ("version: a lower bound that does not parse", |v| v.version = "n/a".into()),
    ("version: an upper bound that does not parse", |v| (v.less_than, v.less_than_or_equal) = (Some("7.*".into()), None)),
    ("version: an open upper bound", |v| (v.less_than, v.less_than_or_equal) = (Some("*".into()), None)),
    ("version: two upper bounds", |v| {
        let end = v.less_than.clone().or(v.less_than_or_equal.clone());
        (v.less_than, v.less_than_or_equal) = (end.clone(), end);
    }),
    ("version: inverted", |v| v.version = "99.12.1".into()),
    ("version: empty", |v| {
        let end = v.less_than.take().or(v.less_than_or_equal.take()).unwrap();
        (v.version, v.less_than) = (end.clone(), Some(end));
    }),
    ("version: exact", |v| v.version = v.less_than.take().or(v.less_than_or_equal.take()).unwrap()),
];

const ITEM: [Change<CnaItem>; 12] = [
    ("item: extra (platforms)", |i| i.extra = true),
    ("item: no default status", |i| i.default_status = None),
    ("item: affected by default", |i| i.default_status = Some("affected".into())),
    ("item: default status unknown", |i| i.default_status = Some("unknown".into())),
    ("item: no versions", |i| i.versions.clear()),
    ("item: only the fixed version", |i| i.versions = vec![cna_version("!1.12.1")]),
    ("item: another product", |i| i.product = Some("LuCI".into())),
    ("item: product n/a", |i| i.product = Some("n/a".into())),
    ("item: a hardware CPE", |i| i.cpes.push("cpe:2.3:h:mikrotik:hex:-:*:*:*:*:*:*:*".into())),
    ("item: a CPE with a version", |i| i.cpes.push("cpe:2.3:o:mikrotik:routeros:7.1:*:*:*:*:*:*:*".into())),
    ("item: a CPE with a channel", |i| i.cpes.push("cpe:2.3:o:mikrotik:routeros:*:*:*:*:ltr:*:*:*".into())),
    ("item: a text that is no CPE", |i| i.cpes.push("routeros".into())),
];

const CNA_RECORD: [Change<CveRecord>; 7] = [
    ("record: extra", |r| r.extra = true),
    ("record: no item", |r| r.cna.clear()),
    ("record: no item is ours", |r| {
        for item in &mut r.cna {
            (item.vendor, item.product, item.cpes) = (Some("Example".into()), Some("Tool".into()), vec![]);
        }
    }),
    ("record: another product of our vendor", |r| {
        r.cna.push(CnaItem { product: Some("Other".into()), ..r.cna[0].clone() });
    }),
    ("record: n/a with a CPE of our vendor", |r| {
        let vendor = r.cna[0].vendor.clone().unwrap().to_lowercase();
        let cpes = vec![format!("cpe:2.3:a:{vendor}:other:*:*:*:*:*:*:*:*")];
        r.cna.push(CnaItem { cpes, ..cna_item("n/a", "n/a", "unaffected", &[">=0 <1.0.0"]) });
    }),
    ("record: our name in capitals", |r| {
        let product = r.cna[0].product.clone().unwrap().to_uppercase().replace(' ', "_");
        r.cna.push(cna_item("n/a", &format!("{product} DEVICES"), "unaffected", &[">=0 <1.0.0"]));
    }),
    ("record: NVD names our vendor", |r| {
        let vendor = r.cna[0].vendor.clone().unwrap().to_lowercase();
        r.configurations.push(config(vec![node(vec![entry(&format!("h:{vendor}:box"), "=-")])]));
    }),
];

fn changed(record: &CveRecord, change: impl FnOnce(&mut CveRecord)) -> CveRecord {
    let mut copy = record.clone();
    change(&mut copy);
    copy
}

/// Each change of the record, of each configuration, of each node, and of each entry of `cpe`.
fn nvd_changes(record: &CveRecord, cpe: &str) -> Vec<(&'static str, CveRecord)> {
    let mut out: Vec<_> = RECORD.iter().map(|(name, f)| (*name, changed(record, f))).collect();
    for (c, conf) in record.configurations.iter().enumerate() {
        out.extend(CONFIG.iter().map(|(name, f)| (*name, changed(record, |r| f(&mut r.configurations[c])))));
        for (n, node) in conf.nodes.iter().enumerate() {
            out.extend(NODE.iter().map(|(name, f)| (*name, changed(record, |r| f(&mut r.configurations[c].nodes[n])))));
            for (m, entry) in node.cpe_match.iter().enumerate() {
                out.push(("entry: extra", changed(record, |r| r.configurations[c].nodes[n].cpe_match[m].extra = true)));
                // The other nodes of an AND do not matter for "not affected".
                if entry.criteria.starts_with(&format!("cpe:2.3:{cpe}:")) {
                    let change = |f: fn(&mut CpeMatch)| changed(record, |r| f(&mut r.configurations[c].nodes[n].cpe_match[m]));
                    out.extend(OUR_ENTRY.iter().map(|(name, f)| (*name, change(*f))));
                }
            }
        }
    }
    out
}

fn cna_changes(record: &CveRecord) -> Vec<(&'static str, CveRecord)> {
    let mut out: Vec<_> = CNA_RECORD.iter().map(|(name, f)| (*name, changed(record, f))).collect();
    for (i, item) in record.cna.iter().enumerate() {
        out.extend(ITEM.iter().map(|(name, f)| (*name, changed(record, |r| f(&mut r.cna[i])))));
        for (v, version) in item.versions.iter().enumerate() {
            let change = |f: fn(&mut CnaVersion)| changed(record, |r| f(&mut r.cna[i].versions[v]));
            out.extend(VERSION.iter().map(|(name, f)| (*name, change(*f))));
            if version.status == "affected" {
                out.extend(AFFECTED_VERSION.iter().map(|(name, f)| (*name, change(*f))));
            }
        }
    }
    out
}

fn assert_no_proof_left(device: &DeviceRef, record: &CveRecord, changes: Vec<(&'static str, CveRecord)>) {
    assert_eq!(value(record, device).0, A::NotAffected, "the record itself must prove it: {record:?}");
    for (name, changed) in changes {
        assert_ne!(&changed, record, "{name}: the change does nothing");
        assert_ne!(value(&changed, device).0, A::NotAffected, "{name}: {changed:?}");
    }
    for device in pre_releases_of(device) {
        assert_ne!(value(record, &device).0, A::NotAffected, "{:?} {:?}: {record:?}", device.firmware, device.channel);
    }
}

/// Each pre-release form of the same numbers, the testing channel, and no firmware.
fn pre_releases_of(device: &DeviceRef) -> Vec<DeviceRef> {
    let text = device.firmware.clone().unwrap();
    let numbers = text.split(' ').next().unwrap();
    let mut out = vec![DeviceRef { firmware: None, ..device.clone() }, DeviceRef { firmware: Some("x".into()), ..device.clone() }];
    let with = |firmware: String| DeviceRef { firmware: Some(firmware), ..device.clone() };
    match device.product.cpe_vendor() {
        "mikrotik" => {
            out.extend(PRE_RELEASES.iter().map(|p| with(format!("{numbers}{p}"))));
            out.push(with(format!("{numbers} (testing)")));
            out.push(DeviceRef { channel: Some(Channel::Testing), ..device.clone() });
        }
        "openwrt" => out.extend(["rc1", "rc9"].iter().map(|p| with(format!("{numbers}-{p}")))),
        _ => {}
    }
    out
}

#[test]
fn a_changed_nvd_record_proves_nothing() {
    let firmware = node(vec![entry(ARCHER, "<1.1.4")]);
    let proofs = [
        (ROUTEROS, routeros("7.12.1 (stable)"), nvd(ROUTEROS, &["<7.10.2"])),
        (ROUTEROS, routeros("7.12.1"), nvd(ROUTEROS, &[">=6.1.0 <=6.49.7", ">7.0.0 <7.10.2"])),
        (ROUTEROS, routeros("6.49.8 (long-term)"), nvd(ROUTEROS, &["<=6.48.7 @ltr", ">=6.34.1 <6.49.7 @-"])),
        (ROUTEROS, routeros("6.45.1"), nvd_of(vec![config(vec![node(vec![entry(ROUTEROS, "<=6.44.3")]), hardware("h:mikrotik:hex:-")])])),
        (
            OPENWRT,
            openwrt("24.10.6"),
            nvd_of(vec![
                config(vec![node(vec![entry(OPENWRT, "<24.10.6")])]),
                config(vec![node(vec![entry(OPENWRT, ">=25.12.0 <25.12.1")])]),
            ]),
        ),
        (ARCHER, archer("1.1.5"), nvd_of(vec![config(vec![firmware, hardware("h:tp-link:archer_ax21:-")])])),
    ];
    let mut changes = 0;
    for (cpe, device, record) in &proofs {
        let changed = nvd_changes(record, cpe);
        changes += changed.len();
        assert_no_proof_left(device, record, changed);
    }
    assert!(changes > 200, "the changes must reach each record: {changes}");
}

#[test]
fn a_changed_cna_record_proves_nothing() {
    let mut with_cpe = cna_item("MikroTik", "RouterOS", "unaffected", &[">=0 <7.10.2", "!7.10.2"]);
    with_cpe.cpes = vec!["cpe:2.3:o:mikrotik:routeros:*:*:*:*:*:*:*:*".into()];
    let proofs = [
        (routeros("7.12.1 (stable)"), cna_of(vec![with_cpe])),
        (openwrt("24.10.6"), cna_of(vec![cna_item("openwrt", "openwrt", "unaffected", &["<=24.10.5 >=0", ">=25.12.0 <25.12.1"])])),
        (archer("1.1.5"), cna_of(vec![cna_item("TP-Link", "Archer AX21", "unaffected", &[">=1.0.0 <1.1.4"])])),
    ];
    let mut changes = 0;
    for (device, record) in &proofs {
        let changed = cna_changes(record);
        changes += changed.len();
        assert_no_proof_left(device, record, changed);
    }
    assert!(changes > 80, "the changes must reach each record: {changes}");
}
