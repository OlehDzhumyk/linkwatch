//! Tests of the Wi-Fi readers and their parsers.

use super::netlink::tests::nla;
use super::*;

fn genl(attrs: &[u8]) -> Vec<u8> {
    [&[0u8, 0, 0, 0][..], attrs].concat()
}

fn survey(t: u64, busy: u64, rx: u64, tx: u64) -> SurveyEntry {
    SurveyEntry {
        freq_mhz: 5180,
        in_use: true,
        noise_dbm: Some(-92),
        active_ms: Some(t),
        busy_ms: Some(busy),
        rx_ms: Some(rx),
        tx_ms: Some(tx),
        ..Default::default()
    }
}

/// Task 0662. The masks (send, receive) of a wiphy message, and the antennas of the radio.
#[test]
fn antennas_of_a_wiphy_message() {
    let rows = [
        ("two for both", Some(0b11u32), Some(0b11u32), Some(2)),
        ("one sends, two receive", Some(0b01), Some(0b11), Some(2)),
        ("chains 0 and 2", Some(0b101), Some(0b101), Some(2)),
        ("the driver does not say it", Some(0), Some(0), None),
        ("a later message of the split answer", None, None, None),
        ("only the receive mask", None, Some(0b1), Some(1)),
    ];
    for (case, tx, rx, want) in rows {
        let mut attrs = nla(ATTR_WIPHY, &0u32.to_ne_bytes());
        for (kind, mask) in [(ATTR_WIPHY_ANTENNA_AVAIL_TX, tx), (ATTR_WIPHY_ANTENNA_AVAIL_RX, rx)] {
            attrs.extend(mask.map(|m| nla(kind, &m.to_ne_bytes())).unwrap_or_default());
        }
        assert_eq!(parse_antennas(genl_payload(&genl(&attrs))), want, "{case}");
    }
    assert_eq!(parse_antennas(&[1, 0, 0]), None, "a damaged message");
}

#[test]
fn channel_load_deltas() {
    let l = channel_load(&survey(1000, 100, 50, 10), &survey(2000, 400, 250, 60), "wlo1").unwrap();
    assert_eq!(l.interval_ms, 1000);
    assert!((l.busy_pct - 30.0).abs() < 1e-9);
    assert!((l.rx_pct.unwrap() - 20.0).abs() < 1e-9);
    assert!((l.tx_pct.unwrap() - 5.0).abs() < 1e-9);
    assert_eq!(l.noise_dbm, Some(-92));
    // Counter reset.
    assert!(channel_load(&survey(1000, 100, 50, 10), &survey(500, 50, 10, 1), "w").is_none());
    assert!(channel_load(&survey(1000, 100, 50, 10), &survey(2000, 400, 40, 60), "w").is_none());
    // No time passed.
    assert!(channel_load(&survey(1000, 100, 50, 10), &survey(1000, 100, 50, 10), "w").is_none());
    // Different channel.
    let mut other = survey(2000, 400, 250, 60);
    other.freq_mhz = 2412;
    assert!(channel_load(&survey(1000, 100, 50, 10), &other, "w").is_none());
    // Missing busy counter.
    let mut nobusy = survey(2000, 0, 0, 0);
    nobusy.busy_ms = None;
    assert!(channel_load(&survey(1000, 100, 50, 10), &nobusy, "w").is_none());
}

/// Task 0548: a missing RX or TX counter is an unknown share, not 0 %; the busy share stays.
#[test]
fn a_missing_rx_or_tx_counter_is_an_unknown_share() {
    type Counters = (Option<u64>, Option<u64>);
    type Row = (&'static str, Counters, Counters, (Option<f64>, Option<f64>));
    // (case, RX and TX of the first survey, of the second, RX and TX share)
    let rows: [Row; 5] = [
        ("both, unchanged: a measured zero", (Some(5), Some(7)), (Some(5), Some(7)), (Some(0.0), Some(0.0))),
        ("no RX", (None, Some(0)), (None, Some(100)), (None, Some(10.0))),
        ("no TX", (Some(0), None), (Some(200), None), (Some(20.0), None)),
        ("neither", (None, None), (None, None), (None, None)),
        ("each in one survey only", (None, Some(0)), (Some(200), None), (None, None)),
    ];
    for (case, first, second, want) in rows {
        let at = |t, busy, (rx_ms, tx_ms)| SurveyEntry { rx_ms, tx_ms, ..survey(t, busy, 0, 0) };
        let l = channel_load(&at(1000, 100, first), &at(2000, 400, second), "w").unwrap();
        assert_eq!((l.rx_pct, l.tx_pct), want, "{case}");
        assert_eq!(l.busy_pct, 30.0, "{case}");
    }
}

/// Task 0685 (V36). The ids are literals of `include/uapi/linux/nl80211.h` (Linux 6.8). A counter that is absent or
/// of a bad length is absent in the entry, and the values of before stay.
#[test]
fn the_survey_has_the_second_half_the_own_network_and_the_scans() {
    const NEW: [(u16, &str); 3] = [(6, "ext_busy_ms"), (11, "bss_rx_ms"), (9, "scan_ms")];
    let entry = |more: &[Vec<u8>]| {
        let info =
            [&[nla(1, &5180u32.to_ne_bytes()), nla(4, &900u64.to_ne_bytes()), nla(5, &90u64.to_ne_bytes())][..], more].concat().concat();
        serde_json::to_value(parse_survey(&nla(0x8000 | ATTR_SURVEY_INFO, &info)).unwrap().unwrap()).unwrap()
    };
    let old = serde_json::json!({"freq_mhz": 5180, "in_use": false, "active_ms": 900, "busy_ms": 90});
    assert_eq!(entry(&[]), old);
    for (id, key) in NEW {
        for (data, want) in [(7u64.to_ne_bytes().to_vec(), Some(7)), (vec![0; 8], Some(0)), (vec![1, 2, 3], None)] {
            let mut line = old.clone();
            line.as_object_mut().unwrap().extend(want.map(|ms: u64| (key.to_string(), ms.into())));
            assert_eq!(entry(&[nla(id, &data)]), line, "{key}: {data:?}");
        }
    }
}

/// Task 0685 (V36): the two new shares. A counter that is absent or lower costs its own share only.
#[test]
fn the_shares_of_the_second_half_and_of_the_own_network() {
    type Pair = (Option<u64>, Option<u64>);
    type Row = (&'static str, Pair, Pair, (Option<f64>, Option<f64>));
    // (case, second half and own network of the first survey, of the second one, the shares)
    let rows: [Row; 5] = [
        ("both", (Some(0), Some(10)), (Some(250), Some(110)), (Some(25.0), Some(10.0))),
        ("no change: a measured zero", (Some(5), Some(5)), (Some(5), Some(5)), (Some(0.0), Some(0.0))),
        ("neither", (None, None), (None, None), (None, None)),
        ("each in one survey only", (None, Some(1)), (Some(1), None), (None, None)),
        ("the second half started again", (Some(500), Some(0)), (Some(3), Some(100)), (None, Some(10.0))),
    ];
    for (case, first, second, want) in rows {
        let at = |t, busy, (ext_busy_ms, bss_rx_ms)| SurveyEntry { ext_busy_ms, bss_rx_ms, ..survey(t, busy, 0, 0) };
        let l = channel_load(&at(1000, 100, first), &at(2000, 400, second), "w").unwrap();
        assert_eq!((l.ext_busy_pct, l.bss_rx_pct), want, "{case}");
        assert_eq!((l.busy_pct, l.rx_pct, l.tx_pct), (30.0, Some(0.0), Some(0.0)), "{case}: the shares of before");
    }
}

fn station_bytes() -> Vec<u8> {
    let txrate = [nla(RATE_INFO_BITRATE32, &8646u32.to_ne_bytes()), nla(RATE_INFO_BITRATE, &1u16.to_ne_bytes())].concat();
    let rxrate = nla(RATE_INFO_BITRATE, &1200u16.to_ne_bytes());
    let info = [
        nla(STA_INFO_SIGNAL, &[(-55i8) as u8]),
        nla(STA_INFO_SIGNAL_AVG, &[(-57i8) as u8]),
        nla(0x8000 | STA_INFO_TX_BITRATE, &txrate),
        nla(0x8000 | STA_INFO_RX_BITRATE, &rxrate),
        nla(STA_INFO_TX_RETRIES, &12u32.to_ne_bytes()),
        nla(STA_INFO_TX_FAILED, &3u32.to_ne_bytes()),
        nla(STA_INFO_BEACON_LOSS, &0u32.to_ne_bytes()),
        nla(STA_INFO_CONNECTED_TIME, &3600u32.to_ne_bytes()),
    ]
    .concat();
    [nla(ATTR_IFINDEX, &3u32.to_ne_bytes()), nla(ATTR_MAC, &[0xaa, 0xbb, 0xcc, 0x01, 0x02, 0x03]), nla(0x8000 | ATTR_STA_INFO, &info)]
        .concat()
}

#[test]
fn station_parse() {
    let mut st = WifiStation::default();
    parse_station(&station_bytes(), &mut st).unwrap();
    assert!(st.connected);
    assert_eq!(st.bssid.as_deref(), Some("aa:bb:cc:01:02:03"));
    assert_eq!(st.signal_dbm, Some(-55));
    assert_eq!(st.signal_avg_dbm, Some(-57));
    assert_eq!(st.tx_bitrate_mbps, Some(864.6));
    assert_eq!(st.rx_bitrate_mbps, Some(120.0));
    assert_eq!(st.tx_retries, Some(12));
    assert_eq!(st.tx_failed, Some(3));
    assert_eq!(st.connected_s, Some(3600));
    // genl helper keeps the header skip consistent.
    let full = genl(&station_bytes());
    let mut st2 = WifiStation::default();
    parse_station(genl_payload(&full), &mut st2).unwrap();
    assert_eq!(st, st2);
}

#[test]
fn station_truncated_is_error_not_panic() {
    let b = station_bytes();
    for cut in 1..b.len() {
        let mut st = WifiStation::default();
        let _ = parse_station(&b[..cut], &mut st);
    }
    let mut st = WifiStation::default();
    assert!(parse_station(&b[..b.len() - 3], &mut st).is_err());
    let mut none = WifiStation::default();
    parse_station(&nla(ATTR_IFINDEX, &3u32.to_ne_bytes()), &mut none).unwrap();
    assert!(!none.connected);
}

#[test]
fn interface_parse() {
    let b =
        [nla(ATTR_SSID, b"HomeNet"), nla(ATTR_WIPHY_FREQ, &5180u32.to_ne_bytes()), nla(ATTR_CHANNEL_WIDTH, &3u32.to_ne_bytes())].concat();
    assert_eq!(parse_interface(&b).unwrap(), IfaceInfo { ssid: Some("HomeNet".into()), freq_mhz: Some(5180), width_mhz: Some(80) });
    let hidden = nla(ATTR_SSID, &[0, 0, 0]);
    assert_eq!(parse_interface(&hidden).unwrap().ssid, None);
}

#[test]
fn survey_parse() {
    let info = [
        nla(SURVEY_INFO_FREQUENCY, &5180u32.to_ne_bytes()),
        nla(SURVEY_INFO_NOISE, &[(-95i8) as u8]),
        nla(SURVEY_INFO_IN_USE, &[]),
        nla(SURVEY_INFO_TIME, &123456u64.to_ne_bytes()),
        nla(SURVEY_INFO_TIME_BUSY, &2345u64.to_ne_bytes()),
        nla(SURVEY_INFO_TIME_RX, &1000u64.to_ne_bytes()),
        nla(SURVEY_INFO_TIME_TX, &200u32.to_ne_bytes()),
    ]
    .concat();
    let b = [nla(ATTR_IFINDEX, &3u32.to_ne_bytes()), nla(0x8000 | ATTR_SURVEY_INFO, &info)].concat();
    let e = parse_survey(&b).unwrap().unwrap();
    assert_eq!(e.freq_mhz, 5180);
    assert!(e.in_use);
    assert_eq!(e.noise_dbm, Some(-95));
    assert_eq!(e.active_ms, Some(123456));
    assert_eq!(e.busy_ms, Some(2345));
    assert_eq!(e.tx_ms, Some(200));
    // Entry without frequency is skipped; without SURVEY_INFO too.
    let nofreq = nla(ATTR_SURVEY_INFO, &nla(SURVEY_INFO_NOISE, &[1]));
    assert_eq!(parse_survey(&nofreq).unwrap(), None);
    assert_eq!(parse_survey(&[]).unwrap(), None);
    // Nested attr with bad inner length.
    let bad = nla(ATTR_SURVEY_INFO, &[200, 0, 1, 0, 0, 0, 0, 0]);
    assert!(parse_survey(&bad).is_err());
}

#[test]
fn in_use_fallback() {
    let mut v = vec![survey(1, 0, 0, 0), survey(1, 0, 0, 0)];
    v[0].in_use = false;
    v[1].in_use = false;
    v[1].freq_mhz = 5500;
    mark_in_use(&mut v, Some(5500));
    assert!(!v[0].in_use && v[1].in_use);
    v[1].in_use = false;
    mark_in_use(&mut v, Some(2412));
    assert!(!v.iter().any(|e| e.in_use));
    v[0].in_use = true;
    mark_in_use(&mut v, Some(5500));
    assert!(!v[1].in_use, "driver flag wins");
}

#[test]
fn ie_parse() {
    let ies = [&[1u8, 2, 0x82, 0x84][..], &[0, 4], b"Caf\xE9".as_ref()].concat();
    let p = parse_ies(&ies);
    assert_eq!((p.ssid.as_deref(), p.width_mhz), (Some("Caf\u{fffd}"), None));
    assert_eq!(parse_ies(&[0, 3, b'a', b'b', b'c']).ssid.as_deref(), Some("abc"));
    assert_eq!(parse_ies(&[0, 0]).ssid, None, "hidden");
    assert_eq!(parse_ies(&[0, 9, b'a']).ssid, None, "truncated");
    assert_eq!(parse_ies(&[1, 200]).ssid, None);
    assert_eq!(parse_ies(&[]).ssid, None);

    // HT Operation (61): sec channel offset = 1 -> 40 MHz
    let mut ht40 = vec![0u8; 22];
    ht40[0] = 6;
    ht40[1] = 1;
    let ies_ht40 = [&[0u8, 2, b'h', b't'][..], &[IE_HT_OPERATION, ht40.len() as u8], &ht40].concat();
    let p = parse_ies(&ies_ht40);
    assert_eq!((p.ssid.as_deref(), p.width_mhz), (Some("ht"), Some(40)));

    // VHT Operation (192): cw=1, ccfs0=42, ccfs1=0 -> 80 MHz
    let ies_vht80 = [&ies_ht40[..], &[IE_VHT_OPERATION, 5, 1, 42, 0, 0, 0]].concat();
    assert_eq!(parse_ies(&ies_vht80).width_mhz, Some(80));

    // VHT Operation (192): cw=1, ccfs0=42, ccfs1=50 (diff=8) -> 160 MHz
    let ies_vht160 = [&ies_ht40[..], &[IE_VHT_OPERATION, 5, 1, 42, 50, 0, 0]].concat();
    assert_eq!(parse_ies(&ies_vht160).width_mhz, Some(160));

    // VHT Operation (192): cw=2 -> 160 MHz
    let ies_vht160_cw2 = [IE_VHT_OPERATION, 5, 2, 50, 0, 0, 0];
    assert_eq!(parse_ies(&ies_vht160_cw2).width_mhz, Some(160));
}

#[test]
fn ie_security_parse() {
    // RSN IE: version=1, group=AES, 1 pairwise AES, 2 AKMs (PSK + SAE), RSN cap=MFPR|MFPC (0x00c0)
    let rsn =
        [IE_RSN, 24, 1, 0, 0x00, 0x0f, 0xac, 4, 1, 0, 0x00, 0x0f, 0xac, 4, 2, 0, 0x00, 0x0f, 0xac, 2, 0x00, 0x0f, 0xac, 8, 0xc0, 0x00];
    let wps = [IE_VENDOR, 4, 0x00, 0x50, 0xf2, 0x04];
    let both = [&rsn[..], &wps[..]].concat();
    let p = parse_ies(&both);
    assert_eq!(classify_security(&p, Some(0x0010)).as_deref(), Some("WPA2/WPA3"));
    assert_eq!(p.pmf, Some("required"));
    assert!(p.wps);

    let tkip = [IE_RSN, 14, 1, 0, 0, 0x0f, 0xac, 2, 1, 0, 0, 0x0f, 0xac, 2, 0, 0];
    let mut bad_tkip = tkip;
    bad_tkip[1] = 14;
    let pt = parse_ies(&bad_tkip);
    assert_eq!(classify_security(&pt, Some(0x0010)).as_deref(), Some("WPA2-TKIP"));
    assert_eq!(classify_security(&ParsedIes::default(), Some(0x0010)).as_deref(), Some("WEP"));
    assert_eq!(classify_security(&ParsedIes::default(), Some(0x0001)).as_deref(), Some("Open"));

    // Truncated RSN must never panic.
    let _ = parse_ies(&[IE_RSN, 3, 1, 0, 0]);
}

/// One scan result with the information elements `ies` and the beacon elements `beacon`.
fn bss_with(ies: &[u8], beacon: &[u8]) -> ScanBss {
    let inner = [
        nla(BSS_BSSID, &[2, 0, 0, 0, 0, 1]),
        nla(BSS_FREQUENCY, &5180u32.to_ne_bytes()),
        nla(BSS_INFORMATION_ELEMENTS, ies),
        nla(BSS_BEACON_IES, beacon),
    ]
    .concat();
    parse_bss(&nla(0x8000 | ATTR_BSS, &inner)).unwrap().unwrap()
}

/// Task 0557: the BSS Load element gives both values or none; a hostile element gives none.
#[test]
fn bss_load_is_both_values_or_absent() {
    let two = |a: &[u8], b: &[u8]| [a, b].concat();
    let good: &[u8] = &[11, 5, 0x02, 0x01, 51, 0xff, 0xff];
    let other: &[u8] = &[11, 5, 9, 0, 9, 0, 0];
    let rows = [
        ("no element", vec![0, 1, b'n'], None),
        ("present, count is little endian", good.to_vec(), Some((258, 51))),
        ("no clients, idle: zero is a value", vec![11, 5, 0, 0, 0, 0, 0], Some((0, 0))),
        ("largest values", vec![11, 5, 255, 255, 255, 0, 0], Some((65535, 255))),
        ("length 0", vec![11, 0], None),
        ("length 4", vec![11, 4, 1, 0, 51, 0], None),
        ("length 6", vec![11, 6, 1, 0, 51, 0, 0, 0], None),
        ("length 255", two(&[11, 255], &[7; 255]), None),
        ("two elements: the first counts", two(good, other), Some((258, 51))),
        ("a malformed one, then a good one", two(&[11, 1, 7], good), Some((258, 51))),
        ("cut at the end of the buffer", good[..6].to_vec(), None),
        ("only the id", vec![11], None),
    ];
    for (what, ies, want) in rows {
        let b = bss_with(&ies, &[]);
        assert_eq!((b.bss_load_stations, b.bss_load_util_255), (want.map(|w| w.0), want.map(|w| w.1)), "{what}");
        let from_beacon = bss_with(&[], &ies);
        assert_eq!(from_beacon, b, "{what}, in the beacon elements");
        let keys = serde_json::to_string(&b).unwrap().matches("bss_load").count();
        assert_eq!(keys, if want.is_some() { 2 } else { 0 }, "{what}: an absent value is absent in the record");
    }
    // The values of two frames are not mixed: the newest frame wins as a pair.
    let b = bss_with(good, other);
    assert_eq!((b.bss_load_stations, b.bss_load_util_255), (Some(258), Some(51)));
    // An element after a malformed one is still read.
    assert_eq!(bss_with(&[11, 1, 7, 0, 1, b'n'], &[]).ssid.as_deref(), Some("n"));
}

#[test]
fn bss_parse() {
    let ies = [&[0u8, 5][..], b"Neigh", &[3, 1, 36]].concat();
    let inner = [
        nla(BSS_BSSID, &[1, 2, 3, 4, 5, 6]),
        nla(BSS_FREQUENCY, &5180u32.to_ne_bytes()),
        nla(BSS_INFORMATION_ELEMENTS, &ies),
        nla(BSS_SIGNAL_MBM, &(-6700i32).to_ne_bytes()),
        nla(BSS_STATUS, &BSS_STATUS_ASSOCIATED.to_ne_bytes()),
        nla(BSS_SEEN_MS_AGO, &250u32.to_ne_bytes()),
    ]
    .concat();
    let b = nla(0x8000 | ATTR_BSS, &inner);
    let r = parse_bss(&b).unwrap().unwrap();
    assert_eq!(r.bssid, "01:02:03:04:05:06");
    assert_eq!(r.ssid.as_deref(), Some("Neigh"));
    assert_eq!(r.channel, Some(36));
    assert_eq!(r.signal_dbm, Some(-67.0));
    assert_eq!(r.seen_ms_ago, Some(250));
    assert!(r.associated);
    for cut in 1..b.len() {
        let _ = parse_bss(&b[..cut]);
    }
    let short_mac = nla(ATTR_BSS, &[nla(BSS_BSSID, &[1, 2]), nla(BSS_FREQUENCY, &2412u32.to_ne_bytes())].concat());
    assert_eq!(parse_bss(&short_mac).unwrap(), None);
}

/// Prints live data from wlo1 (no scan trigger unless permitted).
#[test]
#[ignore = "needs real Wi-Fi hardware (wlo1)"]
fn real_nl80211_wlo1() {
    let mut nl = Nl80211::open().expect("open nl80211");
    let st = nl.station("wlo1").expect("station");
    println!("station: {st:#?}");
    assert!(st.connected);
    let s1 = nl.survey("wlo1").expect("survey");
    println!("survey entries: {}", s1.len());
    for e in s1.iter().filter(|e| e.in_use || e.active_ms.unwrap_or(0) > 0) {
        println!("  {e:?}");
    }
    std::thread::sleep(Duration::from_secs(2));
    let s2 = nl.survey("wlo1").expect("survey 2");
    if let (Some(a), Some(b)) = (s1.iter().find(|e| e.in_use), s2.iter().find(|e| e.in_use)) {
        println!("channel load: {:?}", channel_load(a, b, "wlo1"));
    } else {
        println!("no in-use survey entry");
    }
    match nl.start_scan("wlo1") {
        Ok(()) => println!("start_scan: ok"),
        Err(e) => println!("start_scan: {e:#}"),
    }
    let bss = nl.scan_results("wlo1").expect("scan results");
    println!("scan results: {}", bss.len());
    for b in bss.iter().take(10) {
        println!("  {b:?}");
    }
    assert!(nl.station("nosuchif0").is_err());
}

#[test]
fn reg_alpha2_parse() {
    assert_eq!(parse_reg_alpha2(&nla(ATTR_REG_ALPHA2, b"UA\0")), Some("UA".to_string()));
    assert_eq!(parse_reg_alpha2(&nla(ATTR_REG_ALPHA2, b"00\0")), Some("00".to_string()));
    assert_eq!(parse_reg_alpha2(&[]), None);
}

#[test]
fn fs_b02_power_save_parse() {
    assert_eq!(parse_power_save(&nla(ATTR_PS_STATE, &PS_ENABLED.to_ne_bytes())).unwrap(), Some(true));
    assert_eq!(parse_power_save(&nla(ATTR_PS_STATE, &PS_DISABLED.to_ne_bytes())).unwrap(), Some(false));
    assert_eq!(parse_power_save(&[]).unwrap(), None);
}

/// Review 0825 f5, with a real answer of the kernel: the controller family is always there. No family has the old number.
#[cfg(target_os = "linux")]
#[test]
fn a_request_with_an_old_family_number_works() {
    let mut nl = Nl80211 { sock: GenlSocket::open(NL_TIMEOUT).unwrap(), name: "nlctrl", family: u16::MAX };
    let families = nl.send(NLM_F_REQUEST | NLM_F_DUMP, netlink::CTRL_CMD_GETFAMILY, |b| b).unwrap();
    assert_eq!((families.is_empty(), nl.family), (false, netlink::GENL_ID_CTRL));
}
