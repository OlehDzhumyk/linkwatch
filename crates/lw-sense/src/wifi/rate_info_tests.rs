//! Tests of the station details (task 0223 part a): the nested TX rate (MCS, NSS, width) and the
//! more `NL80211_STA_INFO_*` attributes. The bytes use the numbers of `include/uapi/linux/nl80211.h`
//! (Linux 6.8) as literals, not the constants of the code under test: a wrong constant must fail here.

use super::netlink::tests::nla;
use super::*;

// enum nl80211_sta_info
const INACTIVE_TIME: u16 = 1;
const SIGNAL: u16 = 7;
const TX_BITRATE: u16 = 8;
const CHAIN_SIGNAL: u16 = 25;
const EXPECTED_THROUGHPUT: u16 = 27;
const RX_DROP_MISC: u16 = 28;
const BEACON_RX: u16 = 29;
const FCS_ERROR_COUNT: u16 = 37;
// enum nl80211_rate_info
const R_BITRATE32: u16 = 5;
const R_HT_MCS: u16 = 2;
const R_40: u16 = 3;
const R_VHT_MCS: u16 = 6;
const R_VHT_NSS: u16 = 7;
const R_80: u16 = 8;
const R_80P80: u16 = 9;
const R_160: u16 = 10;
const R_HE_MCS: u16 = 13;
const R_HE_NSS: u16 = 14;
const R_320: u16 = 18;
const R_EHT_MCS: u16 = 19;
const R_EHT_NSS: u16 = 20;

fn flag(kind: u16) -> Vec<u8> {
    nla(kind, &[])
}

fn byte(kind: u16, v: u8) -> Vec<u8> {
    nla(kind, &[v])
}

/// A GET_STATION payload: the AP address, and these STA_INFO attributes (already encoded).
fn station_with(info: &[Vec<u8>]) -> Vec<u8> {
    let info = info.concat();
    [nla(6, &[0xaa, 0xbb, 0xcc, 0x01, 0x02, 0x03]), nla(0x8000 | 21, &info)].concat()
}

fn tx_rate(parts: &[Vec<u8>]) -> Vec<u8> {
    nla(0x8000 | TX_BITRATE, &parts.concat())
}

fn parse(info: &[Vec<u8>]) -> WifiStation {
    let mut st = WifiStation::default();
    parse_station(&station_with(info), &mut st).expect("the station parses");
    assert!(st.connected);
    st
}

/// (tx_mcs, tx_nss, tx_rate_width_mhz) of a station with this TX rate.
fn rate(parts: &[Vec<u8>]) -> (Option<u8>, Option<u8>, Option<u16>) {
    let st = parse(&[tx_rate(parts)]);
    (st.tx_mcs, st.tx_nss, st.tx_rate_width_mhz)
}

#[test]
fn vht_rate_and_expected_throughput() {
    let st = parse(&[
        nla(SIGNAL, &[(-48i8) as u8]),
        tx_rate(&[nla(R_BITRATE32, &8667u32.to_ne_bytes()), byte(R_VHT_MCS, 7), byte(R_VHT_NSS, 2), flag(R_80)]),
        nla(EXPECTED_THROUGHPUT, &400_000u32.to_ne_bytes()),
    ]);
    assert_eq!((st.tx_mcs, st.tx_nss, st.tx_rate_width_mhz), (Some(7), Some(2), Some(80)));
    assert_eq!(st.expected_tput_mbps, Some(400.0), "kbit/s divided by 1000");
    assert_eq!(st.tx_bitrate_mbps, Some(866.7), "the old bitrate still parses");
    assert_eq!(st.signal_dbm, Some(-48));
}

/// One row per case of the brief's state table.
#[test]
fn rate_state_table() {
    let ht = |idx: u8, w: &[Vec<u8>]| rate(&[&[byte(R_HT_MCS, idx)][..], w].concat());
    // HT: index 0-7 one stream, 8-15 two, 16-23 three, 24-31 four; the MCS compares at the same NSS.
    assert_eq!(ht(0, &[]), (Some(0), Some(1), Some(20)), "HT MCS 0, no width flag");
    assert_eq!(ht(7, &[]), (Some(7), Some(1), Some(20)));
    assert_eq!(ht(8, &[]), (Some(0), Some(2), Some(20)), "HT index 8 is MCS 0 on two streams");
    assert_eq!(ht(15, &[flag(R_40)]), (Some(7), Some(2), Some(40)));
    assert_eq!(ht(31, &[flag(R_40)]), (Some(7), Some(4), Some(40)));
    assert_eq!(ht(32, &[]), (None, None, None), "HT index 32 and up (MCS 32, unequal modulation) has no MCS and NSS");
    // VHT.
    assert_eq!(rate(&[byte(R_VHT_MCS, 9), byte(R_VHT_NSS, 1), flag(R_160)]), (Some(9), Some(1), Some(160)));
    assert_eq!(rate(&[byte(R_VHT_MCS, 0), byte(R_VHT_NSS, 3)]), (Some(0), Some(3), Some(20)), "MCS 0 is a value; no width flag is 20");
    // HE.
    assert_eq!(rate(&[byte(R_HE_MCS, 11), byte(R_HE_NSS, 2), flag(R_80)]), (Some(11), Some(2), Some(80)));
    // 80+80 is 160 MHz in total.
    assert_eq!(rate(&[byte(R_HE_MCS, 5), byte(R_HE_NSS, 1), flag(R_80P80)]), (Some(5), Some(1), Some(160)));
    // EHT (Wi-Fi 7) with the 320 MHz flag.
    assert_eq!(rate(&[byte(R_EHT_MCS, 13), byte(R_EHT_NSS, 2), flag(R_320)]), (Some(13), Some(2), Some(320)));
    // The widest flag wins when a driver sets two.
    assert_eq!(rate(&[byte(R_VHT_MCS, 1), byte(R_VHT_NSS, 1), flag(R_80), flag(R_160)]).2, Some(160));
    // MCS without NSS: the NSS stays unknown (not 0, not 1).
    assert_eq!(rate(&[byte(R_VHT_MCS, 4), flag(R_80)]), (Some(4), None, Some(80)));
}

#[test]
fn a_legacy_rate_has_no_mcs_and_no_width() {
    let st = parse(&[tx_rate(&[nla(R_BITRATE32, &540u32.to_ne_bytes()), flag(R_80)])]);
    assert_eq!(st.tx_bitrate_mbps, Some(54.0));
    assert_eq!((st.tx_mcs, st.tx_nss, st.tx_rate_width_mhz), (None, None, None), "a width flag alone says nothing without an MCS");
}

/// Raspberry Pi with brcmfmac: the driver reports the signal and little else.
#[test]
fn a_signal_only_reply_gives_none_for_every_new_field_and_no_new_json_key() {
    let st = parse(&[nla(SIGNAL, &[(-61i8) as u8])]);
    assert_eq!(st.signal_dbm, Some(-61));
    let new = (st.tx_mcs, st.tx_nss, st.tx_rate_width_mhz, st.expected_tput_mbps, st.beacon_rx);
    assert_eq!(new, (None, None, None, None, None));
    assert_eq!((st.rx_drop_misc, st.chain_signal_dbm.as_ref(), st.inactive_ms, st.fcs_errors), (None, None, None, None));
    let json = serde_json::to_string(&st).unwrap();
    for key in [
        "tx_mcs",
        "tx_nss",
        "tx_rate_width_mhz",
        "expected_tput_mbps",
        "beacon_rx",
        "rx_drop_misc",
        "chain_signal_dbm",
        "inactive_ms",
        "fcs_errors",
    ] {
        assert!(!json.contains(key), "{key} must not appear for a driver that does not report it: {json}");
    }
}

#[test]
fn counters_keep_their_width_and_an_absent_one_is_none_not_zero() {
    let big = 5_000_000_000u64; // does not fit a u32
    let st = parse(&[
        nla(INACTIVE_TIME, &1500u32.to_ne_bytes()),
        nla(RX_DROP_MISC, &big.to_ne_bytes()),
        nla(BEACON_RX, &(big + 1).to_ne_bytes()),
        nla(FCS_ERROR_COUNT, &7u32.to_ne_bytes()),
    ]);
    assert_eq!((st.inactive_ms, st.rx_drop_misc, st.beacon_rx, st.fcs_errors), (Some(1500), Some(big), Some(big + 1), Some(7)));
    let zero = parse(&[nla(BEACON_RX, &0u64.to_ne_bytes())]);
    assert_eq!((zero.beacon_rx, zero.rx_drop_misc), (Some(0), None), "a reported 0 is Some(0); an absent counter is None");
}

#[test]
fn chain_signals_keep_at_most_four_values_in_order() {
    // The kernel numbers the entries from 0: one u8 per antenna chain.
    let chains = |n: u8| nla(0x8000 | CHAIN_SIGNAL, &(0..n).flat_map(|i| byte(u16::from(i), (-50 - i as i8) as u8)).collect::<Vec<u8>>());
    assert_eq!(parse(&[chains(2)]).chain_signal_dbm, Some(vec![-50, -51]));
    assert_eq!(parse(&[chains(4)]).chain_signal_dbm, Some(vec![-50, -51, -52, -53]));
    assert_eq!(parse(&[chains(6)]).chain_signal_dbm, Some(vec![-50, -51, -52, -53]), "the fifth and sixth chain are dropped");
    assert_eq!(parse(&[chains(0)]).chain_signal_dbm, None, "an empty list is no value");
    let gap = nla(0x8000 | CHAIN_SIGNAL, &[byte(0, (-50i8) as u8), byte(2, (-60i8) as u8)].concat());
    assert_eq!(parse(&[gap]).chain_signal_dbm, Some(vec![-50, -60]), "chains 0 and 2: by position, no filler for chain 1");
}

/// One bad new attribute loses that field only: the signal, the old counters and the other new
/// fields still parse (no `?` that drops the whole station).
#[test]
fn a_malformed_new_attribute_loses_only_its_field() {
    let st = parse(&[
        nla(SIGNAL, &[(-52i8) as u8]),
        nla(11, &12u32.to_ne_bytes()), // TX_RETRIES
        nla(EXPECTED_THROUGHPUT, &[1, 2]),
        nla(INACTIVE_TIME, &[9]),
        nla(RX_DROP_MISC, &[1, 2, 3]),
        nla(0x8000 | CHAIN_SIGNAL, &[0xff, 0xff, 0, 0]), // a nested list whose entry has a bad length
        nla(FCS_ERROR_COUNT, &3u32.to_ne_bytes()),
        tx_rate(&[nla(R_VHT_MCS, &[]), byte(R_VHT_NSS, 2), flag(R_80)]), // an MCS without data
    ]);
    assert_eq!((st.signal_dbm, st.tx_retries), (Some(-52), Some(12)), "the old fields stay");
    assert_eq!((st.expected_tput_mbps, st.inactive_ms, st.rx_drop_misc, st.chain_signal_dbm), (None, None, None, None));
    assert_eq!(st.fcs_errors, Some(3), "a good new attribute next to the bad ones stays");
    assert_eq!((st.tx_mcs, st.tx_nss, st.tx_rate_width_mhz), (None, Some(2), None), "no MCS means no width");
}

/// Task 0532: a rate nest whose inner attribute is cut costs the fields of that rate only.
#[test]
fn a_truncated_rate_nest_keeps_the_signal_the_counters_and_the_other_rate() {
    const RX_BITRATE: u16 = 14;
    let good = [nla(R_BITRATE32, &8667u32.to_ne_bytes()), byte(R_VHT_MCS, 7), byte(R_VHT_NSS, 2), flag(R_80)].concat();
    // The last inner attribute says 8 bytes and has 4.
    let cut = [&good[..], &8u16.to_ne_bytes(), &R_160.to_ne_bytes()].concat();
    let station = |tx: &[u8], rx: &[u8]| {
        parse(&[
            nla(SIGNAL, &[(-52i8) as u8]),
            nla(0x8000 | TX_BITRATE, tx),
            nla(0x8000 | RX_BITRATE, rx),
            nla(11, &12u32.to_ne_bytes()), // TX_RETRIES
            nla(BEACON_RX, &90u64.to_ne_bytes()),
        ])
    };
    for (case, tx, rx, want) in [
        ("good", &good, &good, (Some(866.7), Some(7), Some(866.7))),
        ("bad TX rate", &cut, &good, (None, None, Some(866.7))),
        ("bad RX rate", &good, &cut, (Some(866.7), Some(7), None)),
        ("both bad", &cut, &cut, (None, None, None)),
    ] {
        let st = station(tx, rx);
        assert_eq!((st.tx_bitrate_mbps, st.tx_mcs, st.rx_bitrate_mbps), want, "{case}");
        assert_eq!(st.bssid.as_deref(), Some("aa:bb:cc:01:02:03"), "{case}");
        assert_eq!((st.signal_dbm, st.tx_retries, st.beacon_rx), (Some(-52), Some(12), Some(90)), "{case}: the rest stays");
    }
}
