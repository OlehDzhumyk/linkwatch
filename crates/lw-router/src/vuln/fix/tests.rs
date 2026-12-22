use super::{Target, advise_within};
use crate::vuln::records::{CnaItem, CveRecord, NvdConfig};
use crate::vuln::test_util::*;
use crate::vuln::types::{Channel, DeviceRef, FixAdvice};
use crate::vuln::verdict::assess;

fn advice(device: &DeviceRef, records: Vec<CveRecord>) -> Option<FixAdvice> {
    let records = records.into_iter().enumerate().map(|(i, r)| with_id(&format!("CVE-{}", i + 1), r)).collect();
    assess(device, &fetched(device, records), now()).advice
}

fn update(version: &str) -> FixAdvice {
    FixAdvice::Update { version: version.into(), new_major: false, unknown: 0, unconfirmed: vec![], check_offered: false }
}

fn cna(default: &str, versions: &[&str]) -> CveRecord {
    cna_of(vec![cna_item("MikroTik", "RouterOS", default, versions)])
}

#[test]
fn the_advised_version_is_the_lowest_one_that_no_cve_affects() {
    let ros = |entries: &[&str]| nvd(ROUTEROS, entries);
    let unknown = 1;
    let cases = [
        ("nothing affects the firmware", routeros("7.16.2"), vec![ros(&["<7.10"])], None),
        ("one fix", routeros("7.16.2"), vec![ros(&["<7.17"])], Some(update("7.17"))),
        // The shape of E16: 7.24.3 is the highest end of the ranges that hold the firmware, and other CVEs still list it.
        (
            "the fix of one CVE is affected by another one",
            routeros("7.16.2"),
            vec![ros(&["<7.24.3"]), ros(&[">=7.20 <7.25"]), ros(&["=7.24.3"])],
            Some(FixAdvice::Update { version: "7.25".into(), new_major: false, unknown, unconfirmed: vec![], check_offered: false }),
        ),
        (
            "an exact version of another CVE",
            routeros("7.16.2"),
            vec![ros(&["<7.24.3"]), ros(&["=7.24.3"]), cna("unaffected", &[">=0 <7.20", "!7.24.4"])],
            Some(FixAdvice::Update { version: "7.24.4".into(), new_major: false, unknown, unconfirmed: vec![], check_offered: false }),
        ),
        ("a pre-release is no fix", routeros("7.16.2"), vec![ros(&["<7.17rc2"]), ros(&["<7.18"])], Some(update("7.18"))),
        ("only a pre-release", routeros("7.16.2"), vec![ros(&["<7.17rc2"])], Some(FixAdvice::NewestOfVendor)),
        (
            "only a pre-release, and the CNA is silent",
            routeros("7.16.2"),
            vec![cna("", &[">=0 <7.17rc2"])],
            Some(FixAdvice::NewestOfVendor),
        ),
        ("an unaffected version of the CNA", routeros("7.16.2"), vec![cna("unaffected", &[">=0 <=7.16.2", "!7.17"])], Some(update("7.17"))),
        ("no fix is stated", routeros("7.16.2"), vec![ros(&["<=7.17"])], Some(FixAdvice::NewestOfVendor)),
        (
            "a version of another product is no candidate",
            openwrt("24.10.3"),
            vec![nvd_of(vec![
                config(vec![node(vec![entry(OPENWRT, "<=24.10.5")])]),
                config(vec![node(vec![entry("a:example:tool", "<24.10.9")])]),
            ])],
            Some(FixAdvice::NewestOfVendor),
        ),
        (
            "a new major version",
            openwrt("24.10.6"),
            vec![nvd(OPENWRT, &["<25.12.5"])],
            Some(FixAdvice::Update { version: "25.12.5".into(), new_major: true, unknown: 0, unconfirmed: vec![], check_offered: false }),
        ),
        // CVE-2026-32721 of §4.6: LuCI beside OpenWrt stays unknown for each candidate.
        (
            "an affecting CVE that no version clears",
            openwrt("24.10.3"),
            vec![nvd_of(vec![config(vec![node(vec![entry(OPENWRT, "<24.10.6"), entry("a:openwrt:luci", "<24.10.6")])])])],
            Some(FixAdvice::NewestOfVendor),
        ),
        (
            "Archer: the vendor must offer it",
            archer("1.1.3 Build 20220101"),
            vec![cna_of(vec![cna_item("TP-Link", "Archer AX21", "unaffected", &[">=0 <1.1.4", "!1.1.5"])])],
            Some(FixAdvice::Update { version: "1.1.5".into(), new_major: false, unknown: 0, unconfirmed: vec![], check_offered: true }),
        ),
        // 1.1.4 without a date does not compare with the bound 1.1.4.
        ("Archer: the usual case", archer("1.1.3"), vec![nvd(ARCHER, &["<1.1.4"])], Some(FixAdvice::NewestOfVendor)),
        (
            "long-term: the vendor must offer it",
            routeros("6.48.6 (long-term)"),
            vec![ros(&["<6.49.7 @*"])],
            Some(FixAdvice::Update { version: "6.49.7".into(), new_major: false, unknown: 0, unconfirmed: vec![], check_offered: true }),
        ),
    ];
    for (name, device, records, want) in cases {
        assert_eq!(advice(&device, records), want, "{name}");
    }
}

#[test]
fn a_fix_that_the_cna_does_not_confirm_is_named() {
    let silent = || cna("", &[">=0 <7.24.2"]);
    let want = |unknown, unconfirmed: &[&str]| {
        let unconfirmed = unconfirmed.iter().map(ToString::to_string).collect();
        Some(FixAdvice::Update { version: "7.24.2".into(), new_major: false, unknown, unconfirmed, check_offered: false })
    };
    assert_eq!(advice(&routeros("7.16.2"), vec![silent()]), want(1, &["CVE-1"]));
    // A CVE that does not affect the firmware now is only counted.
    let later = cna("", &[">=7.20 <7.24.1"]);
    assert_eq!(advice(&routeros("7.16.2"), vec![silent(), later]), want(2, &["CVE-1"]));
    // The shape of E16: the default is `affected`, and 7.25 is above the version that is not affected.
    let by_default = cna("affected", &[">=7.0.0 <7.24.5", "!7.25rc1"]);
    let next = nvd(ROUTEROS, &[">=7.20 <7.25"]);
    let named =
        FixAdvice::Update { version: "7.25".into(), new_major: false, unknown: 1, unconfirmed: vec!["CVE-1".into()], check_offered: false };
    assert_eq!(advice(&routeros("7.16.2"), vec![by_default, next]), Some(named));
    // Two items of the vendor, and one is not read: this is not silence, and no version passes.
    let mut two = silent();
    two.cna.push(cna_item("MikroTik", "RouterOS", "", &["=7.24.2 and some others"]));
    assert_eq!(advice(&routeros("7.16.2"), vec![two]), Some(FixAdvice::NewestOfVendor));
}

/// A candidate must be a plain release (spec §4.6 item 1), and no version is one on the testing
/// channel. So silent data gives no version either (item 7).
#[test]
fn the_testing_channel_gets_no_version() {
    let silent = || cna("", &[">=0 <7.24.2"]);
    let picked = DeviceRef { channel: Some(Channel::Testing), ..routeros("7.16") };
    for device in [routeros("7.16 (testing)"), picked] {
        for record in [nvd(ROUTEROS, &["<7.17"]), silent(), cna("unaffected", &[">=0 <7.24.2", "!7.24.2"])] {
            assert_eq!(advice(&device, vec![record.clone()]), Some(FixAdvice::NewestOfVendor), "{:?}: {record:?}", device.firmware);
        }
    }
}

/// The search has an end for each answer, and a search that stops names no version.
#[test]
fn the_search_for_a_version_has_a_limit() {
    // Each candidate reads all parts, and the second candidate passes. A record with one entry has 4
    // parts: the record, its configuration, the node and the entry.
    let two = || vec![with_id("CVE-1", nvd(ROUTEROS, &["<7.17"])), with_id("CVE-2", nvd(ROUTEROS, &["<7.18"]))];
    let with = |more: CveRecord| [two(), vec![with_id("CVE-3", more)]].concat();
    let item = CnaItem { cpes: vec![String::new(); 5], ..cna_item("Example", "Other", "", &["=1"]) };
    let cases = [
        ("two records", two(), 8),
        ("empty configurations", with(nvd_of(vec![NvdConfig::default(); 3])), 8 + 4),
        ("empty nodes", with(nvd_of(vec![config(vec![node(vec![]); 3])])), 8 + 5),
        ("CNA items", with(cna_of(vec![cna_item("Example", "Other", "", &[]); 3])), 8 + 4),
        ("a version and CPE names", with(cna_of(vec![item])), 8 + 8),
    ];
    let (device, affecting) = (routeros("7.16"), ["CVE-1", "CVE-2"].into());
    for (name, records, parts) in cases {
        let records: Vec<_> = records.iter().collect();
        for (steps, want) in [(2 * parts - 1, None), (2 * parts, Some("7.18"))] {
            let got = advise_within(steps, &records, &Target::new(&device), &affecting);
            let version = match &got {
                Some(FixAdvice::Update { version, .. }) => Some(version.as_str()),
                _ => None,
            };
            assert_eq!(version, want, "{name}, {steps} steps");
        }
    }
}
