use super::*;
use Scheme::{Archer, Openwrt, Routeros};

fn version(scheme: Scheme, text: &str) -> Version {
    Version::parse(scheme, text).unwrap_or_else(|| panic!("{text} must parse"))
}

#[test]
fn a_scheme_refuses_each_text_that_it_does_not_read_completely() {
    let refused = [
        (Routeros, ""),
        (Routeros, "7"),
        (Routeros, "7.20.x"),
        (Routeros, "7.1.2.3"),
        (Routeros, "7.05"),
        (Routeros, "7.15rc"),
        (Routeros, "7.15rc01"),
        (Routeros, "7.15rc1beta2"),
        (Routeros, "7.15dev3"),
        (Routeros, "7.15 (stable)"),
        (Routeros, " 7.15"),
        (Routeros, "v7.15"),
        (Routeros, "0"),
        (Routeros, "*"),
        (Routeros, "-"),
        (Routeros, "unspecified"),
        (Routeros, "7.99999999999"),
        (Openwrt, "SNAPSHOT"),
        (Openwrt, "23.05-SNAPSHOT"),
        (Openwrt, "21.02"),
        (Openwrt, "24.10.0-beta1"),
        (Openwrt, "24.10.0-rc"),
        (Openwrt, "24.10.0 r28000"),
        (Openwrt, "OpenWrt 24.10.0"),
        (Openwrt, "24.1.0"),
        (Openwrt, "24.10.0.1"),
        (Archer, "3_1.1.4"),
        (Archer, "3.6_1.1.4"),
        (Archer, "1.14"),
        (Archer, "1.1.4rc1"),
        (Archer, "1.1.4 Build 2023021"),
        (Archer, "1.1.4 Build 20231319"),
        (Archer, "1.1.4 Build 20230219 rel.12345"),
    ];
    for (scheme, text) in refused {
        assert!(Version::parse(scheme, text).is_none(), "{scheme:?} must refuse {text:?}");
    }
}

#[test]
fn versions_of_one_scheme_have_the_order_of_the_vendor() {
    use Ordering::{Equal, Greater, Less};
    let cases = [
        (Routeros, "7.15alpha9", "7.15beta1", Some(Less)),
        (Routeros, "7.15beta9", "7.15rc1", Some(Less)),
        (Routeros, "7.15rc2", "7.15rc11", Some(Less)),
        (Routeros, "7.15rc1", "7.15", Some(Less)),
        (Routeros, "7.15", "7.15.0", Some(Equal)),
        (Routeros, "7.15.1rc1", "7.15", Some(Greater)),
        (Routeros, "7.9", "7.10", Some(Less)),
        (Openwrt, "24.10.0-rc7", "24.10.0", Some(Less)),
        (Openwrt, "23.05.5", "24.10.0-rc1", Some(Less)),
        (Openwrt, "24.10.10", "24.10.9", Some(Greater)),
        (Archer, "1.1.3", "1.1.4", Some(Less)),
        (Archer, "1.1.5", "1.1.4 Build 20230219", Some(Greater)),
        (Archer, "1.1.4 Build 20230218", "1.1.4 Build 20230219", Some(Less)),
        (Archer, "1.1.4 Build 20230219", "1.1.4 Build 20230219", Some(Equal)),
        // The date decides, and one side does not have it.
        (Archer, "1.1.4", "1.1.4 Build 20230219", None),
        (Archer, "1.1.4", "1.1.4", None),
    ];
    for (scheme, a, b, want) in cases {
        let (left, right) = (version(scheme, a), version(scheme, b));
        assert_eq!(left.compare(&right), want, "{a} against {b}");
        assert_eq!(right.compare(&left), want.map(Ordering::reverse), "{b} against {a}");
    }
}

#[test]
fn versions_of_two_schemes_have_no_order() {
    // Each text parses in both schemes of its row.
    for (text, one, other) in [("7.15.1", Routeros, Archer), ("24.10.1", Openwrt, Routeros), ("24.10.1", Openwrt, Archer)] {
        assert_eq!(version(one, text).compare(&version(other, text)), None, "{one:?} against {other:?}");
        assert_eq!(version(one, text).compare(&version(other, "1.1.1")), None, "{one:?} against {other:?}");
        let bound = Bound { version: version(other, "99.1.1"), inclusive: true };
        assert_eq!(Range::new(None, bound).unwrap().position(&version(one, text)), None);
    }
}

#[test]
fn the_cpe_update_field_is_a_part_of_the_version() {
    let cases = [
        (Routeros, "7.15", "-", Some("7.15")),
        (Routeros, "7.15", "*", Some("7.15")),
        (Routeros, "7.15", "rc11", Some("7.15rc11")),
        (Routeros, "7.15", "beta4", Some("7.15beta4")),
        (Routeros, "7.1", "5", None),
        (Routeros, "7.1", ".5", None),
        (Routeros, "7.15rc1", "rc2", None),
        (Routeros, "7.15", "build_20221125", None),
        (Openwrt, "21.02.0", "rc3", Some("21.02.0-rc3")),
        (Openwrt, "21.02.0", "beta1", None),
        (Archer, "1.1.4", "build_20221125", Some("1.1.4 Build 20221125")),
        (Archer, "1.1.4", "build20220603", Some("1.1.4 Build 20220603")),
        (Archer, "1.1.4", "rc1", None),
        (Archer, "1.1.4 Build 20221125", "build_20221125", None),
        (Archer, "-", "-", None),
    ];
    for (scheme, version, update, want) in cases {
        let got = Version::from_cpe(scheme, version, update);
        assert_eq!(got.as_ref().map(Version::text), want, "{scheme:?} {version} {update}");
    }
}

#[test]
fn the_firmware_form_says_the_channel_and_if_it_is_a_plain_release() {
    use Channel::{LongTerm, Stable, Testing};
    let cases = [
        (Routeros, "7.15.3", None, Some((None, true))),
        (Routeros, " 7.15.3 (stable)\n", None, Some((Some(Stable), true))),
        (Routeros, "6.49.18 (long-term)", None, Some((Some(LongTerm), true))),
        (Routeros, "6.49.18", Some(LongTerm), Some((Some(LongTerm), true))),
        (Routeros, "7.16 (testing)", None, Some((Some(Testing), false))),
        (Routeros, "7.16", Some(Testing), Some((Some(Testing), false))),
        (Routeros, "7.16rc1 (stable)", None, Some((Some(Stable), false))),
        (Routeros, "7.16beta2", None, Some((None, false))),
        // The printed and the picked channel differ: no channel is known.
        (Routeros, "7.16 (stable)", Some(LongTerm), Some((None, true))),
        (Routeros, "7.16 (stable)", Some(Testing), Some((None, false))),
        (Routeros, "7.16 (development)", None, None),
        (Routeros, "7.16 (ltr)", None, None),
        (Routeros, "7.16 (stable", None, None),
        (Openwrt, "24.10.3", None, Some((None, true))),
        (Openwrt, "24.10.3", Some(Testing), Some((None, true))),
        (Openwrt, "24.10.0-rc1", None, Some((None, false))),
        (Openwrt, "24.10.3 (stable)", None, None),
        (Openwrt, "SNAPSHOT", None, None),
        (Archer, "1.1.4", None, Some((None, true))),
        (Archer, "1.1.4 Build 20230219", None, Some((None, true))),
    ];
    for (scheme, text, picked, want) in cases {
        let got = Firmware::parse(scheme, text, picked).map(|f| (f.channel, f.plain_release));
        assert_eq!(got, want, "{scheme:?} {text:?} picked {picked:?}");
    }
}

fn bound(scheme: Scheme, text: &str) -> Bound {
    // `=` in front of the text: the bound is a part of the range.
    let inclusive = text.starts_with('=');
    Bound { version: version(scheme, text.trim_start_matches('=')), inclusive }
}

#[test]
fn an_empty_or_inverted_range_does_not_exist() {
    let cases = [
        (Routeros, "=7.0", "7.1", true),
        (Routeros, "=7.0", "=7.0", true),
        (Routeros, "=7.0", "7.0", false),
        (Routeros, "7.0", "=7.0", false),
        (Routeros, "7.0", "7.0", false),
        (Routeros, "=7.1", "=7.0", false),
        (Routeros, "=7.0", "7.0rc1", false),
        // The two bounds have no order without the build dates.
        (Archer, "=1.1.4", "=1.1.4", false),
        (Archer, "=1.1.4 Build 20230101", "1.1.4 Build 20230219", true),
    ];
    for (scheme, lower, upper, want) in cases {
        let range = Range::new(Some(bound(scheme, lower)), bound(scheme, upper));
        assert_eq!(range.is_some(), want, "{lower} to {upper}");
    }
}

#[test]
fn a_range_gives_a_position_only_when_each_bound_compares() {
    use Position::{Above, Below, Inside};
    let cases = [
        (Routeros, None, "7.1", "1.0", Some(Inside)),
        (Routeros, None, "7.1", "7.1", Some(Above)),
        (Routeros, None, "=7.1", "7.1", Some(Inside)),
        (Routeros, None, "7.16", "7.16rc1", Some(Inside)),
        (Routeros, Some("=7.0"), "7.1", "7.0rc3", Some(Below)),
        (Routeros, Some("=7.0"), "7.1", "7.0", Some(Inside)),
        (Routeros, Some("7.0"), "7.1", "7.0", Some(Below)),
        (Archer, None, "1.1.4", "1.1.3", Some(Inside)),
        (Archer, None, "1.1.4", "1.1.5", Some(Above)),
        (Archer, None, "1.1.4", "1.1.4", None),
        (Archer, None, "1.1.4", "1.1.4 Build 20230219", None),
        (Archer, None, "1.1.4 Build 20230219", "1.1.4", None),
        (Archer, None, "1.1.4 Build 20230219", "1.1.4 Build 20230218", Some(Inside)),
        (Archer, None, "1.1.4 Build 20230219", "1.1.4 Build 20230219", Some(Above)),
        (Archer, Some("=1.1.4"), "1.1.6", "1.1.4 Build 20230219", None),
    ];
    for (scheme, lower, upper, text, want) in cases {
        let range = Range::new(lower.map(|l| bound(scheme, l)), bound(scheme, upper)).unwrap();
        assert_eq!(range.position(&version(scheme, text)), want, "{text} in {lower:?} to {upper}");
    }
}
