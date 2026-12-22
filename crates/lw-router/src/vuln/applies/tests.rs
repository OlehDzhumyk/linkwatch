use super::*;
use crate::vuln::records::{CnaItem, NvdConfig, NvdNode};
use crate::vuln::test_util::*;
use crate::vuln::types::{Applicability as A, Channel, ReasonCode as R};

fn value(record: &CveRecord, device: &DeviceRef) -> (A, R) {
    let judged = judge(record, &Target::new(device));
    (judged.applies, judged.reason)
}

/// A name, and one change of a part of a record.
type Change<T> = (&'static str, fn(&mut T));

type Case = (&'static str, DeviceRef, CveRecord, A, R);

fn check(cases: Vec<Case>) {
    for (name, device, record, applies, reason) in cases {
        assert_eq!(value(&record, &device), (applies, reason), "{name}: {:?}", device.firmware);
    }
}

#[test]
fn nvd_ranges_decide_when_they_are_read_completely() {
    let channels = ["<=6.48.7 @ltr", ">=6.34 <6.49.7 @-"]; // The shape of CVE-2023-30799 (E4).
    let two_branches = ["<24.10.6", ">=25.12.0 <25.12.1"]; // CVE-2026-30871.
    let on_our_hardware = |entries: &[&str]| {
        let firmware = node(entries.iter().map(|e| entry(ARCHER, e)).collect());
        nvd_of(vec![config(vec![firmware, hardware("h:tp-link:archer_ax21:-")])])
    };
    let modified = CveRecord { status: "Modified".into(), ..nvd(ROUTEROS, &["<7.10"]) };
    let undergoing = CveRecord { status: "Undergoing Analysis".into(), ..nvd(ROUTEROS, &["<7.10"]) };
    let other_vendor = config(vec![node(vec![entry("o:example:os", "<9.9.9")])]);
    let mut beside_other = nvd(ROUTEROS, &["<7.10"]);
    beside_other.configurations.push(other_vendor);
    check(vec![
        ("inside", routeros("7.9"), nvd(ROUTEROS, &["<7.10"]), A::Affected, R::InRange),
        ("at the end that is excluded", routeros("7.10"), nvd(ROUTEROS, &["<7.10"]), A::NotAffected, R::FixedIn),
        ("at the end that is included", routeros("7.10"), nvd(ROUTEROS, &["<=7.10"]), A::Affected, R::InRange),
        ("above the last listed", routeros("7.11"), nvd(ROUTEROS, &["<=7.10"]), A::NotAffected, R::AboveLastListed),
        ("below", routeros("6.49"), nvd(ROUTEROS, &[">=7.0 <7.10"]), A::NotAffected, R::BelowRange),
        ("exact", routeros("7.15rc1"), nvd(ROUTEROS, &["=7.15 +rc1"]), A::Affected, R::ExactMatch),
        ("an exact version with a bound", routeros("7.9"), nvd(ROUTEROS, &["=7.9 <7.10"]), A::Unknown, R::NotRead),
        ("two equal ends, one is included", routeros("7.11"), nvd(ROUTEROS, &["<7.10", "<=7.10"]), A::NotAffected, R::AboveLastListed),
        ("another exact version", routeros("7.16"), nvd(ROUTEROS, &["=7.15"]), A::Unknown, R::ListIncomplete),
        // CVE-2020-11881: a range beside exact versions.
        ("a range and exact versions", routeros("7.16"), nvd(ROUTEROS, &["<6.46.5", "=7.0 +beta4"]), A::Unknown, R::ListIncomplete),
        // CVE-2024-20081 (E14): the list does not name 23.05, and the vendor does.
        ("a list of versions", openwrt("23.05.0"), nvd(OPENWRT, &["=19.07.0", "=21.02.0", "=22.03.5"]), A::Unknown, R::ListIncomplete),
        ("two branches, the old one", openwrt("24.10.5"), nvd(OPENWRT, &two_branches), A::Affected, R::InRange),
        ("two branches, the fix of the old one", openwrt("24.10.6"), nvd(OPENWRT, &two_branches), A::NotAffected, R::FixedIn),
        ("two branches, the new one", openwrt("25.12.0"), nvd(OPENWRT, &two_branches), A::Affected, R::InRange),
        ("no version is stated", routeros("7.16"), nvd(ROUTEROS, &["=-"]), A::Unknown, R::NotRead),
        ("no bound is stated", routeros("7.16"), nvd(ROUTEROS, &["@*"]), A::Unknown, R::NotRead),
        ("stable, fixed", routeros("6.49.7 (stable)"), nvd(ROUTEROS, &channels), A::NotAffected, R::FixedIn),
        ("stable, inside", routeros("6.48.0 (stable)"), nvd(ROUTEROS, &channels), A::Affected, R::InRange),
        ("long-term, inside", routeros("6.48.6 (long-term)"), nvd(ROUTEROS, &channels), A::Affected, R::InRange),
        ("long-term in the stable range", routeros("6.49.6 (long-term)"), nvd(ROUTEROS, &channels), A::Unknown, R::ChannelDiffers),
        ("no channel is known", routeros("6.48.0"), nvd(ROUTEROS, &channels), A::Unknown, R::ChannelUnknown),
        ("no channel, above both", routeros("7.1"), nvd(ROUTEROS, &channels), A::Unknown, R::ChannelUnknown),
        ("no channel, each channel", routeros("7.10"), nvd(ROUTEROS, &["<7.10 @*"]), A::NotAffected, R::FixedIn),
        ("no range for the channel", routeros("7.10 (stable)"), nvd(ROUTEROS, &["<7.10 @ltr"]), A::Unknown, R::ChannelDiffers),
        ("a channel word that is not read", routeros("7.9 (stable)"), nvd(ROUTEROS, &["<7.10 @lts"]), A::Unknown, R::NotRead),
        ("a channel of a product without channels", openwrt("24.10.6"), nvd(OPENWRT, &["<24.10.6 @-"]), A::Unknown, R::NotRead),
        ("a corrected record", routeros("7.10"), modified, A::NotAffected, R::FixedIn),
        ("an analysis that is not ready", routeros("7.10"), undergoing, A::Unknown, R::NotRead),
        ("another vendor does not matter", routeros("7.10"), beside_other, A::NotAffected, R::FixedIn),
        ("our hardware", archer("1.1.3"), on_our_hardware(&["<1.1.4"]), A::Affected, R::InRange),
        ("our hardware, fixed", archer("1.1.5"), on_our_hardware(&["<1.1.4"]), A::NotAffected, R::FixedIn),
    ]);
}

/// The firmware is inside the range, but the record says something about it that no rule reads.
#[test]
fn a_configuration_that_is_not_read_gives_no_affected() {
    let changed = |change: fn(&mut NvdConfig)| {
        let mut record = nvd(ROUTEROS, &["<7.10"]);
        change(&mut record.configurations[0]);
        record
    };
    let cases: [Change<NvdConfig>; 7] = [
        ("the configuration is negated", |c| c.negate = Some(true)),
        ("the configuration has an unknown field", |c| c.extra = true),
        ("the node is negated", |c| c.nodes[0].negate = Some(true)),
        ("the node has an unknown field", |c| c.nodes[0].extra = true),
        ("the node is an AND", |c| c.nodes[0].operator = Some("AND".into())),
        ("the entry is not vulnerable", |c| c.nodes[0].cpe_match[0].vulnerable = false),
        ("the entry has an unknown field", |c| c.nodes[0].cpe_match[0].extra = true),
    ];
    check(vec![("not changed", routeros("7.9"), changed(|_| ()), A::Affected, R::InRange)]);
    check(cases.map(|(name, change)| (name, routeros("7.9"), changed(change), A::Unknown, R::NotRead)).into());
}

#[test]
fn hardware_that_is_not_proved_gives_no_affected() {
    let with = |h: NvdNode| nvd_of(vec![config(vec![node(vec![entry(ARCHER, "<1.1.4")]), h])]);
    let routeros_on = |h| nvd_of(vec![config(vec![node(vec![entry(ROUTEROS, "<=6.44.3")]), h])]);
    let mut bound = hardware("h:tp-link:archer_ax21:*");
    bound.cpe_match[0].end_including = Some("3.0".into());
    let mut vulnerable = hardware("h:tp-link:archer_ax21:-");
    vulnerable.cpe_match[0].vulnerable = true;
    let ccr = "h:mikrotik:ccr1009-7g-1c-1s\\+:-";
    check(vec![
        ("each version", archer("1.1.3"), with(hardware("h:tp-link:archer_ax21:*")), A::Affected, R::InRange),
        // CVE-2023-27346.
        ("a hardware revision", archer("1.1.3"), with(hardware("h:tp-link:archer_ax21:3.0")), A::Unknown, R::HardwareUnmatched),
        ("a hardware bound", archer("1.1.3"), with(bound), A::Unknown, R::HardwareUnmatched),
        ("another model", archer("1.1.3"), with(hardware("h:tp-link:archer_ax20:-")), A::Unknown, R::HardwareUnmatched),
        ("vulnerable hardware", archer("1.1.3"), with(vulnerable), A::Unknown, R::HardwareUnmatched),
        // CVE-2019-13074: RouterOS on listed models.
        ("RouterOS hardware", routeros("6.44"), routeros_on(hardware(ccr)), A::Unknown, R::HardwareUnmatched),
        ("the firmware node is false", routeros("6.45"), routeros_on(hardware(ccr)), A::NotAffected, R::AboveLastListed),
    ]);
}

#[test]
fn cna_ranges_decide_when_nvd_does_not_name_the_vendor() {
    let ros = |default: &str, versions: &[&str]| cna_of(vec![cna_item("MikroTik", "RouterOS", default, versions)]);
    // The shape of CVE-2026-89021 (E13).
    let from_zero = || ros("unaffected", &[">=0 <7.24.2"]);
    let mut elsewhere = from_zero();
    elsewhere.configurations = vec![config(vec![node(vec![entry("a:example:tool", "<9.9.9")])])];
    let elsewhere_unread = CveRecord { cna: ros("", &["=7.24.2 and older"]).cna, ..elsewhere.clone() };
    let mut ours_unread = from_zero();
    ours_unread.configurations = vec![config(vec![node(vec![entry("h:mikrotik:hex", "=-")])])];
    let mut no_type = from_zero();
    no_type.cna[0].versions[0].version_type = None;
    let mut unaffected_range = ros("unaffected", &[">=0 <7.10", ">=7.10 <7.24.2"]);
    unaffected_range.cna[0].versions[1].status = "unaffected".into();
    let mut below_one = ros("", &[">=0 <7.10"]);
    below_one.cna.push(cna_item("MikroTik", "RouterOS", "unaffected", &[">=7.30 <7.31"]));
    let mut platforms = ros("affected", &["=7.0"]);
    platforms.cna[0].extra = true;
    check(vec![
        ("from 0, inside", routeros("7.24"), from_zero(), A::Affected, R::CnaRange),
        ("from 0, fixed", routeros("7.24.2"), from_zero(), A::NotAffected, R::CnaRange),
        ("from *", routeros("7.25"), ros("unaffected", &[">=* <7.24.2"]), A::NotAffected, R::CnaRange),
        ("from unspecified", routeros("7.25"), ros("unaffected", &[">=unspecified <=7.24.2"]), A::NotAffected, R::CnaRange),
        ("a fixed version beside it", routeros("7.25"), ros("unaffected", &[">=0 <7.24.2", "!7.24.2"]), A::NotAffected, R::CnaRange),
        ("exact 0 does not parse", routeros("7.25"), ros("unaffected", &[">=0 <7.24.2", "=0"]), A::Unknown, R::NotAnalysed),
        ("up to * does not parse", routeros("7.25"), ros("unaffected", &[">=0 <*"]), A::Unknown, R::NotAnalysed),
        ("NVD names another product, a sentence", routeros("7.25"), elsewhere_unread, A::Unknown, R::NotRead),
        ("NVD names another product", routeros("7.25"), elsewhere, A::NotAffected, R::CnaRange),
        ("NVD names our vendor", routeros("7.25"), ours_unread, A::Unknown, R::MixedProducts),
        ("a range without a type", routeros("7.25"), no_type, A::Unknown, R::NotAnalysed),
        ("an exact version", routeros("7.10"), ros("unaffected", &["=7.10"]), A::Affected, R::CnaRange),
        ("another exact version", routeros("7.11"), ros("unaffected", &["=7.10"]), A::Unknown, R::ListIncomplete),
        ("no range", routeros("7.11"), ros("unaffected", &["!7.10"]), A::Unknown, R::NotAnalysed),
        ("no version at all", routeros("7.11"), ros("unaffected", &[]), A::Unknown, R::NotAnalysed),
        ("no default status, above", routeros("7.25"), ros("", &[">=0 <7.24.2"]), A::Unknown, R::CnaSilent),
        ("no default status, below", routeros("6.49"), ros("", &[">=7.0 <7.24.2"]), A::Unknown, R::NotAnalysed),
        ("affected by default", routeros("7.25"), ros("affected", &[">=7.0 <7.24.2"]), A::Affected, R::CnaRange),
        ("affected by default, below the fix", routeros("7.24"), ros("affected", &["!7.24.2"]), A::Affected, R::CnaRange),
        ("affected by default, the fix", routeros("7.24.2"), ros("affected", &["!7.24.2"]), A::Unknown, R::NotAnalysed),
        ("affected by default, above the fix", routeros("7.25"), ros("affected", &["!7.24.2"]), A::Unknown, R::NotAnalysed),
        // The shape of CVE-2026-103903 (E16): the default does not decide above the version that is not affected.
        (
            "affected by default, above the range and the fix",
            routeros("7.25"),
            ros("affected", &[">=7.0.0 <7.24.5", "!7.25rc1"]),
            A::Unknown,
            R::CnaSilent,
        ),
        (
            "affected by default, between the range and the fix",
            routeros("7.24.5"),
            ros("affected", &[">=7.0.0 <7.24.5", "!7.25rc1"]),
            A::Affected,
            R::CnaRange,
        ),
        ("a range that is not affected is no version list", routeros("7.25"), unaffected_range, A::Unknown, R::CnaSilent),
        // One item is silent, but a range of the other one is above the firmware.
        ("silent, and below another range", routeros("7.25"), below_one, A::Unknown, R::NotAnalysed),
        ("a default status that is not read", routeros("7.25"), ros("maybe", &[">=0 <7.24.2"]), A::Unknown, R::NotAnalysed),
        (
            "a fix that does not compare",
            archer("1.1.4"),
            cna_of(vec![cna_item("TP-Link", "Archer AX21", "affected", &[">=0 <1.1.3", "!1.1.4"])]),
            A::Unknown,
            R::BuildUnknown,
        ),
        ("affected by default, no entry", routeros("7.25"), ros("affected", &[]), A::Unknown, R::NotAnalysed),
        ("affected by default, a sentence", routeros("7.25"), ros("affected", &["=7.24 and older"]), A::Unknown, R::NotAnalysed),
        ("platforms", routeros("7.0"), platforms, A::Unknown, R::NotAnalysed),
        ("a sentence", routeros("7.25"), ros("", &["=7.15.3, 7.16.2"]), A::Unknown, R::NotAnalysed),
        (
            "no item is ours",
            routeros("7.25"),
            cna_of(vec![cna_item("Example", "Tool", "unaffected", &[">=0 <1.2.3"])]),
            A::Unknown,
            R::NotAnalysed,
        ),
        ("no data at all", routeros("7.25"), cna_of(vec![]), A::Unknown, R::NotAnalysed),
        ("only another product", routeros("7.25"), nvd("a:example:tool", &["<9.9.9"]), A::Unknown, R::OtherProduct),
    ]);
}

#[test]
fn the_two_sources_together() {
    let both = |nvd_entry: &str, item: CnaItem| CveRecord { cna: vec![item], ..nvd(ROUTEROS, &[nvd_entry]) };
    let ros = |default: &str, version: &str| cna_item("MikroTik", "RouterOS", default, &[version]);
    check(vec![
        ("they disagree", routeros("7.12"), both("<7.10", ros("unaffected", ">=0 <7.14")), A::Unknown, R::SourcesDisagree),
        ("the default status disagrees", routeros("7.12"), both("<7.10", ros("affected", ">=7.0 <7.8")), A::Unknown, R::SourcesDisagree),
        ("NVD says affected", routeros("7.9"), both("<7.10", ros("unaffected", ">=0 <7.5")), A::Affected, R::InRange),
        ("only the CNA is read", routeros("7.12"), both("=7.10", ros("unaffected", ">=0 <7.14")), A::Affected, R::CnaRange),
        // The owner accepted this one: the limit `cna_text_not_read` states it.
        ("a CNA sentence does not stop NVD", routeros("7.12"), both("<7.10", ros("", "=7.12.1, 7.13")), A::NotAffected, R::FixedIn),
        ("the CNA does not replace NVD", routeros("7.15"), both("=7.10", ros("unaffected", ">=0 <7.14")), A::Unknown, R::ListIncomplete),
    ]);
}

#[test]
fn an_openwrt_range_beside_luci_proves_no_fix() {
    let luci = || cna_item("OpenWrt", "LuCI", "unaffected", &[">=0 <24.10.6"]);
    let system = || cna_item("OpenWrt", "OpenWrt", "unaffected", &[">=0 <24.10.6"]);
    let one_node = nvd_of(vec![config(vec![node(vec![entry(OPENWRT, "<24.10.6"), entry("a:openwrt:luci", "<24.10.6")])])]);
    let two_configs =
        nvd_of(vec![config(vec![node(vec![entry(OPENWRT, "<24.10.6")])]), config(vec![node(vec![entry("a:openwrt:luci", "<24.10.6")])])]);
    check(vec![
        ("NVD, one node", openwrt("24.10.6"), one_node.clone(), A::Unknown, R::MixedProducts),
        ("NVD, two configurations", openwrt("24.10.6"), two_configs, A::Unknown, R::MixedProducts),
        ("NVD, inside", openwrt("24.10.3"), one_node, A::Affected, R::InRange),
        ("CNA", openwrt("24.10.6"), cna_of(vec![system(), luci()]), A::Unknown, R::MixedProducts),
        ("CNA, only LuCI", openwrt("24.10.6"), cna_of(vec![luci()]), A::Unknown, R::MixedProducts),
        ("CNA, inside", openwrt("24.10.3"), cna_of(vec![luci(), system()]), A::Affected, R::CnaRange),
        ("CNA, only the system", openwrt("24.10.6"), cna_of(vec![system()]), A::NotAffected, R::CnaRange),
    ]);
}

#[test]
fn archer_build_dates_decide_only_when_both_sides_have_one() {
    let cna = |upper: &str| {
        let mut item = cna_item("TP-Link", "Archer AX21", "unaffected", &[">=0 <1.0.0"]);
        item.versions[0].less_than = Some(upper.to_string());
        cna_of(vec![item])
    };
    let bound = "1.1.4 Build 20230219";
    check(vec![
        ("no date in NVD", archer("1.1.4"), nvd(ARCHER, &["<1.1.4"]), A::Unknown, R::BuildUnknown),
        ("a date only in the firmware", archer("1.1.4 Build 20230301"), nvd(ARCHER, &["<1.1.4"]), A::Unknown, R::BuildUnknown),
        ("a date only in the bound", archer("1.1.4"), cna(bound), A::Unknown, R::BuildUnknown),
        ("both dates, older", archer("1.1.4 Build 20230218"), cna(bound), A::Affected, R::CnaRange),
        ("both dates, the fix", archer("1.1.4 Build 20230219"), cna(bound), A::NotAffected, R::CnaRange),
        ("the numbers decide", archer("1.1.3"), cna(bound), A::Affected, R::CnaRange),
        ("CNA text of E6", archer("1.1.5"), cna("1.14 Build 20230219"), A::Unknown, R::NotAnalysed),
        ("an exact build", archer("1.1.4 Build 20221125"), nvd(ARCHER, &["=1.1.4 +build_20221125"]), A::Affected, R::ExactMatch),
        ("an exact version without a date", archer("1.1.4"), nvd(ARCHER, &["=1.1.4"]), A::Unknown, R::BuildUnknown),
        ("a hardware revision in the version", archer("1.1.5"), nvd(ARCHER, &["=3_1.1.4"]), A::Unknown, R::NotRead),
    ]);
}

#[test]
fn a_pre_release_is_never_not_affected() {
    let ros = |entry: &str| nvd(ROUTEROS, &[entry]);
    let cna = |version: &str| cna_of(vec![cna_item("MikroTik", "RouterOS", "unaffected", &[version])]);
    let picked = DeviceRef { channel: Some(Channel::Testing), ..routeros("7.16") };
    check(vec![
        ("OpenWrt rc below its release", openwrt("25.12.0-rc1"), nvd(OPENWRT, &[">=25.12.0 <25.12.1"]), A::Unknown, R::PreRelease),
        ("rc below its release", routeros("7.0rc3"), ros(">=7.0 <7.1"), A::Unknown, R::PreRelease),
        ("beta below its release", routeros("7.0beta5"), ros(">=7.0 <7.1"), A::Unknown, R::PreRelease),
        ("rc above an included end", routeros("7.16rc1"), ros("<=7.15"), A::Unknown, R::PreRelease),
        ("the testing channel, printed", routeros("7.16 (testing)"), ros("<=7.15"), A::Unknown, R::PreRelease),
        ("the testing channel, picked", picked, ros("<=7.15"), A::Unknown, R::PreRelease),
        ("CNA, rc below its release", routeros("7.0rc3"), cna(">=7.0 <7.1"), A::Unknown, R::PreRelease),
        ("CNA, rc above an included end", routeros("7.16rc1"), cna(">=0 <=7.15"), A::Unknown, R::PreRelease),
        ("CNA, the testing channel", routeros("7.16 (testing)"), cna(">=0 <=7.15"), A::Unknown, R::PreRelease),
        ("inside stays affected", routeros("7.16rc1"), ros("<7.16"), A::Affected, R::InRange),
        ("CNA, inside stays affected", routeros("7.16rc1"), cna(">=0 <7.16"), A::Affected, R::CnaRange),
    ]);
}

#[test]
fn an_unknown_firmware_proves_nothing() {
    let kev_by_default = || cna_of(vec![cna_item("MikroTik", "RouterOS", "affected", &["!99.0"])]);
    let none = DeviceRef { firmware: None, ..routeros("") };
    check(vec![
        ("no firmware, affected by default", none.clone(), kev_by_default(), A::Unknown, R::FirmwareUnknown),
        ("no firmware, a range", none, nvd(ROUTEROS, &["<7.10"]), A::Unknown, R::FirmwareUnknown),
        ("an empty text", routeros("  "), nvd(ROUTEROS, &["<7.10"]), A::Unknown, R::FirmwareUnknown),
        ("a snapshot", openwrt("SNAPSHOT"), nvd(OPENWRT, &["<24.10.6"]), A::Unknown, R::FirmwareUnparsed),
        ("another channel word", routeros("7.16 (development)"), kev_by_default(), A::Unknown, R::FirmwareUnparsed),
    ]);
}

#[test]
fn the_finding_names_the_version_after_the_range() {
    let judged = |device: &DeviceRef, record: &CveRecord| {
        let judged = judge(record, &Target::new(device));
        (judged.fixed_in, judged.last_listed)
    };
    let some = |v: &str| Some(v.to_string());
    let two = nvd(OPENWRT, &["<24.10.6", ">=25.12.0 <25.12.1"]);
    assert_eq!(judged(&openwrt("24.10.3"), &two), (some("24.10.6"), None));
    assert_eq!(judged(&openwrt("25.12.0"), &two), (some("25.12.1"), None));
    assert_eq!(judged(&openwrt("24.10.7"), &two), (some("24.10.6"), None), "the range above the firmware is not its fix");
    // The end of one range is no fix when the same CVE still affects that version.
    assert_eq!(judged(&routeros("7.5"), &nvd(ROUTEROS, &["<7.10", "<7.20"])), (None, None), "another range holds the end");
    let cna = cna_item("MikroTik", "RouterOS", "unaffected", &[">=0 <7.14"]);
    let both = CveRecord { cna: vec![cna], ..nvd(ROUTEROS, &["<7.10"]) };
    assert_eq!(judged(&routeros("7.9"), &both), (None, None), "the CNA lists the end");
    assert_eq!(judged(&routeros("7.15"), &both), (None, None), "the same above both ranges");
    // Nor when a comparison with the end has no result: an older build of 1.1.4 can have the defect (E6).
    assert_eq!(judged(&archer("1.1.3"), &nvd(ARCHER, &["<1.1.4"])), (None, None));
    // An included end is the last affected version, never "fixed in".
    let last = nvd(ROUTEROS, &["<=7.10"]);
    assert_eq!(judged(&routeros("7.9"), &last), (None, some("7.10")));
    assert_eq!(judged(&routeros("7.11"), &last), (None, some("7.10")));
    // The range of another channel is not named.
    let channels = nvd(ROUTEROS, &["<=6.48.7 @ltr", ">=6.34 <6.49.7 @-"]);
    assert_eq!(judged(&routeros("6.49.8 (long-term)"), &channels), (None, some("6.48.7")));
}

#[test]
fn the_evidence_states_the_ranges_of_this_product_only() {
    let mut record = nvd(ROUTEROS, &["<=6.48.7 @ltr", ">=6.34 <6.49.7 @-", "=7.15 +rc1"]);
    record.configurations.push(config(vec![node(vec![entry("a:example:tool", "<9.9.9")])]));
    record.cna = vec![cna_item("MikroTik", "RouterOS", "", &[">=0 <6.49.7", "!6.49.7"]), cna_item("Example", "Tool", "", &["=1.0.0"])];
    let want = ["NVD: <=6.48.7 (ltr)", "NVD: >=6.34 <6.49.7 (stable)", "NVD: 7.15 rc1", "CNA: >=0 <6.49.7", "CNA: 6.49.7 (unaffected)"];
    assert_eq!(evidence(&record, &Target::new(&routeros("7.1"))), want);
}

mod changes;
