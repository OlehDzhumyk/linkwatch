//! The label and the password answer of a scan entry, for each kind of AKM list.

use crate::model::{ScanBss, WifiPassword};
use crate::wifi::netlink::tests::nla;
use crate::wifi::nl80211::*;
use crate::wifi::parse_bss;

/// The capability field: ESS with the privacy bit, and without it.
const ENCRYPTED: u16 = 0x0011;
const NOT_ENCRYPTED: u16 = 0x0001;

/// The suite count and the suites of `oui`.
fn suites(oui: [u8; 3], types: &[u8]) -> Vec<u8> {
    let list = types.iter().flat_map(|t| [oui[0], oui[1], oui[2], *t]);
    [types.len() as u8, 0].into_iter().chain(list).collect()
}

fn element(id: u8, data: &[u8]) -> Vec<u8> {
    [&[id, data.len() as u8][..], data].concat()
}

/// An RSN element: version 1, group and pairwise AES, the AKM list, the capabilities.
fn rsn(akms: &[u8]) -> Vec<u8> {
    let oui = [0x00, 0x0f, 0xac];
    element(IE_RSN, &[&[1, 0, 0x00, 0x0f, 0xac, 4][..], &suites(oui, &[4]), &suites(oui, akms), &[0, 0]].concat())
}

/// A WPA vendor element: version 1, group and pairwise TKIP, the AKM list.
fn wpa(akms: &[u8]) -> Vec<u8> {
    let oui = [0x00, 0x50, 0xf2];
    element(IE_VENDOR, &[&[0x00, 0x50, 0xf2, 1, 1, 0, 0x00, 0x50, 0xf2, 2][..], &suites(oui, &[2]), &suites(oui, akms)].concat())
}

/// An element without its last `n` bytes, with a length that fits.
fn cut(mut element: Vec<u8>, n: usize) -> Vec<u8> {
    element.truncate(element.len() - n);
    element[1] -= n as u8;
    element
}

fn bss(frame: &[u8], beacon: &[u8], capability: Option<u16>) -> ScanBss {
    let mut inner = [
        nla(BSS_BSSID, &[2, 0, 0, 0, 0, 1]),
        nla(BSS_FREQUENCY, &5180u32.to_ne_bytes()),
        nla(BSS_INFORMATION_ELEMENTS, frame),
        nla(BSS_BEACON_IES, beacon),
    ]
    .concat();
    if let Some(c) = capability {
        inner.extend(nla(BSS_CAPABILITY, &c.to_ne_bytes()));
    }
    parse_bss(&nla(0x8000 | ATTR_BSS, &inner)).unwrap().unwrap()
}

use WifiPassword::{No, NotKnown, Yes};

#[test]
fn each_akm_list_has_its_label_and_its_password_answer() {
    let and = |a: Vec<u8>, b: Vec<u8>| [a, b].concat();
    let mut version_2 = rsn(&[2]);
    version_2[2] = 2;
    let vendor_akm = {
        let mut e = rsn(&[2]);
        let at = e.len() - 6;
        e[at..at + 3].copy_from_slice(&[0x50, 0x6f, 0x9a]);
        e
    };
    let mut buffer_ends = and(rsn(&[2]), wpa(&[1]));
    buffer_ends.truncate(buffer_ends.len() - 1);
    // The labels of mixed lists are the ones from before task 0570.
    #[rustfmt::skip]
    let rows: Vec<(&str, Vec<u8>, &str, WifiPassword)> = vec![
        ("PSK", rsn(&[2]), "WPA2", Yes),
        ("each PSK suite", rsn(&[2, 4, 6]), "WPA2", Yes),
        ("SAE", rsn(&[8]), "WPA3", Yes),
        ("each SAE suite", rsn(&[8, 9, 24, 25]), "WPA3", Yes),
        ("PSK + SAE", rsn(&[2, 8]), "WPA2/WPA3", Yes),
        ("OWE", rsn(&[18]), "OWE", No),
        ("OWE + PSK", rsn(&[18, 2]), "WPA2", No),
        ("OWE + SAE", rsn(&[18, 8]), "WPA3", No),
        ("OWE + 802.1X", rsn(&[18, 1]), "WPA2", No),
        ("802.1X", rsn(&[1]), "WPA2", No),
        ("802.1X + PSK", rsn(&[1, 2]), "WPA2", No),
        ("unknown", rsn(&[99]), "WPA2", NotKnown),
        ("unknown + PSK", rsn(&[99, 2]), "WPA2", NotKnown),
        ("unknown + OWE", rsn(&[99, 18]), "WPA2", No),
        ("an AKM of a vendor", vendor_akm, "WPA2", NotKnown),
        ("empty", rsn(&[]), "WPA2", NotKnown),
        ("cut in the AKM list", cut(rsn(&[2, 2]), 5), "WPA2", NotKnown),
        ("cut before the AKM list", cut(rsn(&[2]), 8), "WPA2", NotKnown),
        ("cut in the group cipher, privacy bit set", cut(rsn(&[2]), 16), "WEP", NotKnown),
        ("another version", version_2, "WEP", NotKnown),
        ("WPA PSK", wpa(&[2]), "WPA", Yes),
        ("WPA 802.1X", wpa(&[1]), "WPA", No),
        ("WPA unknown", wpa(&[99]), "WPA", NotKnown),
        ("WPA empty", wpa(&[]), "WPA", NotKnown),
        ("WPA cut", cut(wpa(&[2]), 1), "WPA", NotKnown),
        ("RSN PSK, WPA PSK", and(rsn(&[2]), wpa(&[2])), "WPA2", Yes),
        ("RSN PSK, WPA 802.1X", and(rsn(&[2]), wpa(&[1])), "WPA2", No),
        ("RSN PSK, WPA cut", and(rsn(&[2]), cut(wpa(&[2]), 1)), "WPA2", NotKnown),
        ("RSN OWE, WPA PSK", and(rsn(&[18]), wpa(&[2])), "WPA2", No),
        ("RSN PSK, the buffer ends in the next element", buffer_ends, "WPA2", NotKnown),
        ("no element, privacy bit: WEP", vec![], "WEP", No),
    ];
    for (case, ies, label, password) in rows {
        let want = (Some(label), password);
        for (place, b) in [("response", bss(&ies, &[], Some(ENCRYPTED))), ("beacon", bss(&[], &ies, Some(ENCRYPTED)))] {
            assert_eq!((b.security.as_deref(), b.password), want, "{case}, in the {place}");
        }
    }
}

#[test]
fn open_and_a_frame_that_was_not_read_differ() {
    let open = bss(&[], &[], Some(NOT_ENCRYPTED));
    assert_eq!((open.security.as_deref(), open.password), (Some("Open"), No));
    let not_read = bss(&[], &[], None);
    assert_eq!((not_read.security, not_read.password), (None, NotKnown));
}

/// The AKM lists of the two frames of one access point count together.
#[test]
fn one_frame_without_a_password_is_enough_for_no() {
    let b = bss(&rsn(&[2]), &rsn(&[18]), Some(ENCRYPTED));
    assert_eq!((b.security.as_deref(), b.password), (Some("WPA2"), No));
    let b = bss(&rsn(&[2]), &rsn(&[99]), Some(ENCRYPTED));
    assert_eq!(b.password, NotKnown);
}

/// The answer stays in this process: the record of a scan is as before.
#[test]
fn the_password_answer_is_in_no_record() {
    let text = serde_json::to_string(&bss(&rsn(&[2]), &[], Some(ENCRYPTED))).unwrap();
    assert!(text.contains("\"security\":\"WPA2\"") && !text.contains("password"), "{text}");
}
