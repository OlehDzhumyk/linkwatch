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

// Task 0685. More numbers of `include/uapi/linux/nl80211.h` (Linux 6.8), again as literals.
const RX_PACKETS: u16 = 9;
const TX_PACKETS: u16 = 10;
const RX_RATE: u16 = 14;
const BSS_PARAM: u16 = 15;
const STA_FLAGS: u16 = 17;
const RX_BYTES64: u16 = 23;
const TX_BYTES64: u16 = 24;
const CHAIN_SIGNAL_AVG: u16 = 26;
const TID_STATS: u16 = 31;
const RX_DURATION: u16 = 32;
const TX_DURATION: u16 = 39;
const BEACON_SIGNAL_AVG: u16 = 30;
const ACK_SIGNAL_AVG: u16 = 35;
const R_SHORT_GI: u16 = 4;
const R_5: u16 = 12;
const R_HE_GI: u16 = 15;
const R_HE_RU: u16 = 17;
const R_EHT_GI: u16 = 21;

/// The keys of task 0685 in the stored line of `st`, with their values.
fn new_keys(st: &WifiStation) -> serde_json::Value {
    const NEW: [&str; 20] = [
        "tx_packets",
        "rx_packets",
        "tx_bytes",
        "rx_bytes",
        "rx_mcs",
        "rx_nss",
        "rx_rate_width_mhz",
        "rx_guard_ns",
        "chain_signal_avg_dbm",
        "wmm",
        "mfp",
        "short_slot",
        "dtim_period",
        "tx_class_frames",
        "tx_class_retries",
        "tx_class_failed",
        "tx_airtime_us",
        "rx_airtime_us",
        "ack_signal_avg_dbm",
        "beacon_signal_avg_dbm",
    ];
    let mut line = serde_json::to_value(st).unwrap();
    line.as_object_mut().unwrap().retain(|k, _| NEW.contains(&k.as_str()));
    line
}

/// The state table of the counters (V30, V35): absent, 0, a value, a bad length, the wrap, a new association.
#[test]
fn a_counter_is_a_value_or_absent_and_zero_airtime_is_absent() {
    let all = |v32: u32, v64: u64| {
        let (a, b) = (v32.to_ne_bytes(), v64.to_ne_bytes());
        parse(&[
            nla(TX_PACKETS, &a),
            nla(RX_PACKETS, &a),
            nla(TX_BYTES64, &b),
            nla(RX_BYTES64, &b),
            nla(TX_DURATION, &b),
            nla(RX_DURATION, &b),
        ])
    };
    assert_eq!(new_keys(&parse(&[nla(11, &12u32.to_ne_bytes())])), serde_json::json!({}), "retries without a frame count: no 0 as a base");
    assert_eq!(
        new_keys(&all(7, 5_000_000_000)),
        serde_json::json!({"tx_packets": 7, "rx_packets": 7, "tx_bytes": 5_000_000_000u64, "rx_bytes": 5_000_000_000u64,
            "tx_airtime_us": 5_000_000_000u64, "rx_airtime_us": 5_000_000_000u64})
    );
    // mac80211 gives 0 for the airtime of a driver that does not measure it. A frame count of 0 is a count.
    assert_eq!(new_keys(&all(0, 0)), serde_json::json!({"tx_packets": 0, "rx_packets": 0, "tx_bytes": 0, "rx_bytes": 0}));
    // The last value before the wrap, then after it or after a new association: each one as the kernel gives it.
    assert_eq!((all(u32::MAX, 1).tx_packets, all(3, 1).tx_packets), (Some(u32::MAX), Some(3)));
    // brcmfmac: only the 32-bit byte counters (2 and 3), which wrap.
    assert_eq!(new_keys(&parse(&[nla(2, &9u32.to_ne_bytes()), nla(3, &9u32.to_ne_bytes())])), serde_json::json!({}));
}

#[test]
fn each_direction_goes_to_its_own_field() {
    let st = parse(&[
        nla(TX_PACKETS, &1u32.to_ne_bytes()),
        nla(RX_PACKETS, &2u32.to_ne_bytes()),
        nla(TX_BYTES64, &3u64.to_ne_bytes()),
        nla(RX_BYTES64, &4u64.to_ne_bytes()),
        nla(TX_DURATION, &5u64.to_ne_bytes()),
        nla(RX_DURATION, &6u64.to_ne_bytes()),
    ]);
    assert_eq!((st.tx_packets, st.rx_packets, st.tx_bytes, st.rx_bytes), (Some(1), Some(2), Some(3), Some(4)));
    assert_eq!((st.tx_airtime_us, st.rx_airtime_us), (Some(5), Some(6)));
}

/// V31: (MCS, streams, width, guard interval) of the received rate; the sent rate stays as it was.
#[test]
fn received_rate_state_table() {
    let rx = |parts: &[Vec<u8>]| {
        let st = parse(&[nla(0x8000 | RX_RATE, &parts.concat())]);
        assert_eq!((st.tx_mcs, st.tx_nss, st.tx_rate_width_mhz), (None, None, None), "the received rate is not the sent one");
        (st.rx_mcs, st.rx_nss, st.rx_rate_width_mhz, st.rx_guard_ns)
    };
    let he = |more: &[Vec<u8>]| rx(&[&[byte(R_HE_MCS, 9), byte(R_HE_NSS, 2)][..], more].concat());
    assert_eq!(rx(&[byte(R_HT_MCS, 15), flag(R_40), flag(R_SHORT_GI)]), (Some(7), Some(2), Some(40), Some(400)));
    assert_eq!(rx(&[byte(R_VHT_MCS, 0), byte(R_VHT_NSS, 1)]), (Some(0), Some(1), Some(20), Some(800)), "no flag: the long interval");
    assert_eq!(he(&[flag(R_80), byte(R_HE_GI, 0)]), (Some(9), Some(2), Some(80), Some(800)));
    assert_eq!(he(&[flag(R_160), byte(R_HE_GI, 1)]), (Some(9), Some(2), Some(160), Some(1600)));
    assert_eq!(he(&[byte(R_HE_GI, 3)]).3, None, "a code that the kernel does not have");
    assert_eq!(he(&[]).3, None, "HE without the attribute: not known, not 800");
    assert_eq!(he(&[byte(R_HE_GI, 2), byte(R_HE_RU, 4)]), (Some(9), Some(2), None, Some(3200)), "a part of the channel is not 20 MHz");
    assert_eq!(rx(&[byte(R_HT_MCS, 3), flag(R_5)]).2, None, "5 MHz is not 20 MHz");
    assert_eq!(rx(&[byte(R_EHT_MCS, 13), byte(R_EHT_NSS, 2), flag(R_320), byte(R_EHT_GI, 1)]), (Some(13), Some(2), Some(320), Some(1600)));
    assert_eq!(rx(&[nla(R_BITRATE32, &540u32.to_ne_bytes()), flag(R_SHORT_GI)]), (None, None, None, None), "a legacy rate");
    assert_eq!(rx(&[byte(R_HT_MCS, 32)]), (None, None, None, None), "no single MCS");
}

/// V32: as the last signal per chain. An average of 0 is a chain without a measurement.
#[test]
fn the_average_of_each_chain_is_there_for_all_or_absent() {
    let avg = |chains: &[(u16, i8)]| {
        let list: Vec<u8> = chains.iter().flat_map(|&(i, dbm)| byte(i, dbm as u8)).collect();
        parse(&[nla(0x8000 | CHAIN_SIGNAL_AVG, &list)])
    };
    assert_eq!(avg(&[(0, -50), (2, -61)]).chain_signal_avg_dbm, Some(vec![-50, -61]));
    assert_eq!(avg(&[(0, -50), (2, -61)]).chain_signal_dbm, None, "the last signal is another attribute");
    assert_eq!(avg(&[(0, -50), (1, 0)]).chain_signal_avg_dbm, None);
    assert_eq!(avg(&[]).chain_signal_avg_dbm, None);
}

/// L4 of the platform maximum: the signal of the acknowledgements and of the beacons. 0 is no measurement.
#[test]
fn the_second_signal_values_are_a_signal_or_absent() {
    let st = |ack: i8, beacon: i8| new_keys(&parse(&[nla(ACK_SIGNAL_AVG, &[ack as u8]), nla(BEACON_SIGNAL_AVG, &[beacon as u8])]));
    assert_eq!(st(-61, -128), serde_json::json!({"ack_signal_avg_dbm": -61, "beacon_signal_avg_dbm": -128}));
    assert_eq!(st(0, -48), serde_json::json!({"beacon_signal_avg_dbm": -48}));
    assert_eq!(st(-48, 0), serde_json::json!({"ack_signal_avg_dbm": -48}));
    assert_eq!(st(5, 127), serde_json::json!({}), "a value above 0 dBm is no signal of an access point");
}

/// V33. WME is bit 3 and MFP is bit 4 of the mask and of the set.
#[test]
fn a_flag_without_its_mask_bit_is_not_known() {
    let flags = |mask: u32, set: u32| {
        let st = parse(&[nla(STA_FLAGS, &[mask.to_ne_bytes(), set.to_ne_bytes()].concat())]);
        (st.wmm, st.mfp)
    };
    assert_eq!(flags(0b11000, 0b01000), (Some(true), Some(false)));
    assert_eq!(flags(0b11000, 0b10000), (Some(false), Some(true)));
    assert_eq!(flags(0b01000, 0b11000), (Some(true), None), "brcmfmac: MFP is not in the mask");
    assert_eq!(flags(0, 0), (None, None));
    let st = parse(&[nla(STA_FLAGS, &0b11000u32.to_ne_bytes())]);
    assert_eq!((st.wmm, st.mfp), (None, None), "a mask without a set");
}

#[test]
fn the_slot_time_and_the_dtim_period_of_the_network() {
    let bss = |parts: &[Vec<u8>]| {
        let st = parse(&[nla(0x8000 | BSS_PARAM, &parts.concat())]);
        (st.short_slot, st.dtim_period)
    };
    let interval = nla(5, &100u16.to_ne_bytes());
    assert_eq!(bss(&[flag(3), byte(4, 2), interval.clone()]), (Some(true), Some(2)));
    assert_eq!(bss(&[flag(1), flag(2), byte(4, 0), interval.clone()]), (Some(false), None), "a DTIM period of 0: no beacon was read yet");
    assert_eq!(bss(&[flag(3), nla(4, &[]), interval]), (Some(true), None), "a bad DTIM period costs only itself");
    assert_eq!(bss(&[]), (None, None), "an empty nest says nothing");
}

/// The nest of one TID: (frames, repeated, failed). The kernel numbers the entries from TID + 1.
fn tid(n: u16, counts: [Option<u64>; 3]) -> Vec<u8> {
    let parts: Vec<u8> = (2u16..).zip(counts).filter_map(|(k, v)| v.map(|v| nla(k, &v.to_ne_bytes()))).flatten().collect();
    nla(0x8000 | (n + 1), &parts)
}

/// V34: 17 entries become four classes and the rest. A class with a missing part is not known.
#[test]
fn the_counts_per_class_are_whole_or_absent() {
    let classes = |tids: Vec<Vec<u8>>| {
        // A frame count that the sums below agree with.
        let mut keys = new_keys(&parse(&[nla(0x8000 | TID_STATS, &tids.concat()), nla(TX_PACKETS, &5000u32.to_ne_bytes())]));
        assert_eq!(keys.as_object_mut().unwrap().remove("tx_packets"), Some(5000.into()));
        keys
    };
    let each = |n: u16| [Some(1u64 << n), Some(0), Some(u64::from(n))];
    // Each TID has its own bit, so a TID in a wrong class shows.
    let all = |with: &dyn Fn(u16) -> Vec<u8>| classes((0..17).map(with).collect());
    let frames = serde_json::json!({"be": 0b1001, "bk": 0b110, "vi": 0b11_0000, "vo": 0b1100_0000, "other": 0x1_ff00});
    let failed = serde_json::json!({"be": 3, "bk": 3, "vi": 9, "vo": 13, "other": 108});
    let zero = serde_json::json!({"be": 0, "bk": 0, "vi": 0, "vo": 0, "other": 0});
    // One entry in full, as mac80211 sends it: RX_MSDU (1), the padding (5) and the queue statistics (6), whose own
    // numbers 2 to 4 are not counters of the TID.
    let queue: Vec<u8> = (1u16..=10).flat_map(|k| nla(k, &77u32.to_ne_bytes())).collect();
    let full = |n: u16| {
        let [sent, again, failed] = [2u16, 3, 4].map(|k| nla(k, &each(n)[usize::from(k) - 2].unwrap().to_ne_bytes()));
        let parts = [nla(1, &99u64.to_ne_bytes()), nla(5, &[]), sent, nla(5, &[]), again, failed, nla(0x8000 | 6, &queue)];
        nla(0x8000 | (n + 1), &parts.concat())
    };
    let good = all(&|n| if n == 4 { full(n) } else { tid(n, each(n)) });
    assert_eq!(good, serde_json::json!({"tx_class_frames": frames, "tx_class_retries": zero, "tx_class_failed": failed}));
    // A driver that does not report acknowledgements: only the frames.
    assert_eq!(all(&|n| tid(n, [each(n)[0], None, None])), serde_json::json!({"tx_class_frames": frames}));
    let without = |class: &str| {
        let mut want = frames.clone();
        want.as_object_mut().unwrap().remove(class);
        want
    };
    let cut = |n: u16| nla(0x8000 | (n + 1), &[9, 0, 2, 0]); // an inner attribute longer than its nest
    assert_eq!(all(&|n| if n == 5 { cut(n) } else { tid(n, each(n)) })["tx_class_frames"], without("vi"), "one bad entry");
    assert_eq!(
        classes((0..16).map(|n| tid(n, each(n))).collect())["tx_class_frames"],
        without("other"),
        "no entry for frames without a TID"
    );
    assert_eq!(all(&|n| tid(n, [Some(u64::MAX), None, None])), serde_json::json!({}), "a sum that does not fit");
    assert_eq!(classes(vec![]), serde_json::json!({}));
}

/// Review 0685 r1 f2, r2 f1: the class counts are there only when TX_PACKETS is large enough and their sum has its frames.
#[test]
fn class_counts_far_below_the_frame_count_are_absent() {
    const WRAP: u64 = 1 << 32;
    // (case, frames of best effort, frames without a class, TX_PACKETS, the counts are there)
    let rows: [(&str, u64, u64, Option<u64>, bool); 22] = [
        ("the same count, a true 0 in three classes", 5000, 0, Some(5000), true),
        ("offload: no frame has a class", 0, 0, Some(1_000_000), false),
        ("offload: the frames before the keys have one", 2, 38, Some(1_000_000), false),
        ("offload: 5 frames with a class, 15 without", 0, 5, Some(20), false),
        ("offload: the largest sum at the start, below the minimum", 155, 100, Some(1020), false),
        ("offload: the largest sum at the start, at the minimum", 155, 100, Some(1024), false),
        // The accepted limit (review 0685 r3 f1): one lost answer makes the start of a block acknowledgement session 1 s
        // long. 790 frames have no class, but the counts are stored. No fixed minimum removes this case.
        ("offload: a slow session start, the accepted limit", 300, 10, Some(1100), true),
        ("just below the minimum", 1023, 0, Some(1023), false),
        ("at the minimum", 1024, 0, Some(1024), true),
        ("control and null frames beside the classes", 5000, 5, Some(5500), true),
        ("at the limit", 200, 100, Some(1200), true),
        ("one above the limit", 200, 100, Some(1201), false),
        ("just after the association", 1, 4, Some(6), false),
        ("both 0", 0, 0, Some(0), false),
        ("large packets: more segments than packets", 45_000, 0, Some(1024), true),
        ("before the wrap", WRAP - 1, 0, Some(WRAP - 1), true),
        ("just after the wrap", WRAP, 0, Some(0), false),
        ("after the wrap", WRAP + 5000, 0, Some(5000), true),
        ("offload, a count near the wrap", 2, 38, Some(WRAP - 1), false),
        ("a sum whose product does not fit", 1 << 62, 0, Some(WRAP - 1), true),
        ("no TX_PACKETS: nothing to compare", 5000, 5, None, false),
        ("no TX_PACKETS and no frames", 0, 0, None, false),
    ];
    for (case, be, other, packets, there) in rows {
        let frames = |n| {
            if n == 0 {
                be
            } else if n == 16 {
                other
            } else {
                0
            }
        };
        let tids: Vec<u8> = (0..17).flat_map(|n| tid(n, [Some(frames(n)), Some(0), Some(0)])).collect();
        let mut info = vec![nla(0x8000 | TID_STATS, &tids)];
        info.extend(packets.map(|n| nla(TX_PACKETS, &u32::try_from(n).unwrap().to_ne_bytes())));
        let zero = serde_json::json!({"be": 0, "bk": 0, "vi": 0, "vo": 0, "other": 0});
        let mut want = serde_json::json!({});
        if there {
            let sent = serde_json::json!({"be": be, "bk": 0, "vi": 0, "vo": 0, "other": other});
            want = serde_json::json!({"tx_class_frames": sent, "tx_class_retries": zero, "tx_class_failed": zero});
        }
        want.as_object_mut().unwrap().extend(packets.map(|n| ("tx_packets".to_string(), n.into())));
        assert_eq!(new_keys(&parse(&info)), want, "{case}");
    }
    // A bad entry: the other classes stay when they have the frames without it, else nothing proves them.
    for (packets, there) in [(1600u32, true), (1_000_000, false)] {
        let tids = (0..17).flat_map(|n| if n == 5 { nla(0x8000 | 6, &[9, 0, 2, 0]) } else { tid(n, [Some(100), Some(0), Some(0)]) });
        let st = parse(&[nla(0x8000 | TID_STATS, &tids.collect::<Vec<u8>>()), nla(TX_PACKETS, &packets.to_ne_bytes())]);
        assert_eq!(st.tx_class_frames.map(|c| (c.be, c.vi)), there.then_some((Some(200), None)), "{packets}");
    }
}

/// A bad length of each attribute of task 0685 costs only its own field. TX_PACKETS costs the class counts too: nothing
/// is left to compare them with.
#[test]
fn a_bad_attribute_of_task_0685_loses_only_its_field() {
    let good: Vec<(u16, Vec<u8>, &[&str])> = vec![
        (TX_PACKETS, 5000u32.to_ne_bytes().to_vec(), &["tx_packets", "tx_class_frames", "tx_class_retries", "tx_class_failed"]),
        (RX_PACKETS, 1u32.to_ne_bytes().to_vec(), &["rx_packets"]),
        (TX_BYTES64, 1u64.to_ne_bytes().to_vec(), &["tx_bytes"]),
        (RX_BYTES64, 1u64.to_ne_bytes().to_vec(), &["rx_bytes"]),
        (TX_DURATION, 1u64.to_ne_bytes().to_vec(), &["tx_airtime_us"]),
        (RX_DURATION, 1u64.to_ne_bytes().to_vec(), &["rx_airtime_us"]),
        (RX_RATE, [byte(R_VHT_MCS, 1), byte(R_VHT_NSS, 1)].concat(), &["rx_mcs", "rx_nss", "rx_rate_width_mhz", "rx_guard_ns"]),
        (CHAIN_SIGNAL_AVG, byte(0, (-50i8) as u8), &["chain_signal_avg_dbm"]),
        (ACK_SIGNAL_AVG, vec![(-50i8) as u8], &["ack_signal_avg_dbm"]),
        (BEACON_SIGNAL_AVG, vec![(-50i8) as u8], &["beacon_signal_avg_dbm"]),
        (STA_FLAGS, [0x18u32.to_ne_bytes(), 0u32.to_ne_bytes()].concat(), &["wmm", "mfp"]),
        (BSS_PARAM, byte(4, 1), &["short_slot", "dtim_period"]),
        (TID_STATS, (0..17).flat_map(|n| tid(n, [Some(1000); 3])).collect(), &["tx_class_frames", "tx_class_retries", "tx_class_failed"]),
    ];
    let station = |bad: Option<u16>| {
        let mut info = vec![nla(SIGNAL, &[(-52i8) as u8]), nla(11, &12u32.to_ne_bytes())];
        info.extend(good.iter().map(|(k, data, _)| nla(*k, if bad == Some(*k) { &[7, 0, 1] } else { data })));
        parse(&info)
    };
    let whole = new_keys(&station(None));
    assert_eq!(whole.as_object().unwrap().len(), 20, "each new field is in the row that must lose it: {whole}");
    for (kind, _, fields) in &good {
        let st = station(Some(*kind));
        let mut want = whole.clone();
        want.as_object_mut().unwrap().retain(|k, _| !fields.contains(&k.as_str()));
        assert_eq!(new_keys(&st), want, "attribute {kind}");
        assert_eq!((st.signal_dbm, st.tx_retries), (Some(-52), Some(12)), "attribute {kind}: the values of before stay");
    }
}
