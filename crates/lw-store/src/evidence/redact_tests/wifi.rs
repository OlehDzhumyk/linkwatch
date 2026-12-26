//! The bundle copy of the records of the radio.

use super::*;

/// Task 0561: the bundle copy of a scan keeps the client count and the channel utilisation that an
/// access point announces, 0 also. An access point that sends none has no key. No other field of
/// the network is new in the copy.
#[test]
fn a_scan_keeps_the_announced_load_of_an_access_point() {
    const BASE: [&str; 5] = ["associated", "bssid", "freq_mhz", "seen_ms_ago", "wps"];
    for (stations, util) in [(None, None), (Some(0), Some(0)), (Some(7), Some(1)), (Some(12), Some(255)), (Some(3), None)] {
        let bss = ScanBss {
            bssid: NEIGHBOUR_BSSID.into(),
            ssid: Some(NEIGHBOUR_SSID.into()),
            freq_mhz: 2412,
            seen_ms_ago: Some(5),
            bss_load_stations: stations,
            bss_load_util_255: util,
            ..ScanBss::default()
        };
        let rec = Record::Scan(ScanReport {
            iface: "wlo1".into(),
            bss: vec![bss],
            fresh: true,
            reason: stations.map(|_| ScanReport::BUSY_CHANNEL.into()),
        });
        let e = crate::model::Envelope { v: 1, run: "r".into(), seq: 1, ts: t0(), mono_ns: 0, rec };
        let (_, v) = redact::Redactor::new([&e]).line(&e).unwrap();
        // Task 0558: no key without a reason (not `null`); a wrong type is no string either.
        match stations {
            Some(_) => assert_eq!(v.get("reason"), Some(&serde_json::json!("busy_channel")), "{v}"),
            None => assert!(v.as_object().unwrap().get("reason").is_none(), "no `reason` key, and not null: {v}"),
        }
        let got = v["bss"][0].as_object().unwrap();
        assert_eq!(got.get("bss_load_stations").map(|n| n.as_u64()), stations.map(|n: u16| Some(u64::from(n))), "{v}");
        assert_eq!(got.get("bss_load_util_255").map(|n| n.as_u64()), util.map(|n: u8| Some(u64::from(n))), "{v}");
        let mut keys: Vec<&str> = got.keys().map(String::as_str).filter(|k| !k.starts_with("bss_load_")).collect();
        keys.sort_unstable();
        assert_eq!(keys, BASE, "{v}");
        assert_eq!(got["bssid"], "nb1", "{v}");
        assert!(!v.to_string().contains(NEIGHBOUR_SSID), "{v}");
    }
}

/// Task 0685: of the new station fields the bundle has the two signal values. A raw total is never in it.
#[test]
fn a_station_has_the_two_signals_and_no_new_total() {
    let class = serde_json::json!({"be": 1, "bk": 0, "vi": 0, "vo": 0, "other": 0});
    let kept = serde_json::json!({"type": "wifi", "iface": "wlo1", "connected": true, "tx_retries": 7, "ack_signal_avg_dbm": -51,
        "beacon_signal_avg_dbm": -52});
    let left_out = serde_json::json!({"tx_packets": 1, "rx_packets": 1, "tx_bytes": 1, "rx_bytes": 1, "rx_mcs": 9, "rx_nss": 2,
        "rx_rate_width_mhz": 80, "rx_guard_ns": 800, "chain_signal_avg_dbm": [-50], "wmm": true, "mfp": true, "short_slot": true,
        "dtim_period": 2, "tx_class_frames": class, "tx_class_retries": class, "tx_class_failed": class, "tx_airtime_us": 1,
        "rx_airtime_us": 1});
    assert_eq!(kept_by_the_bundle(&kept, &left_out), kept);
}

/// Task 0685: the bundle has the two new shares, 0 also, and none of the new survey totals.
#[test]
fn a_channel_load_has_the_new_shares_and_a_survey_no_new_total() {
    let load = serde_json::json!({"type": "channel_load", "iface": "wlo1", "freq_mhz": 5180, "busy_pct": 9.0, "interval_ms": 10_000,
        "ext_busy_pct": 3.0, "bss_rx_pct": 0.0});
    let mut seen = bundled(load.clone())["value"].clone();
    seen.as_object_mut().unwrap().insert("type".into(), "channel_load".into());
    assert_eq!(seen, load);
    let entry = serde_json::json!({"freq_mhz": 5180, "in_use": true, "busy_ms": 8});
    let mut stored = entry.clone();
    let totals = serde_json::json!({"ext_busy_ms": 5, "bss_rx_ms": 0, "scan_ms": 3});
    stored.as_object_mut().unwrap().extend(totals.as_object().unwrap().clone());
    let read: crate::model::SurveyEntry = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), stored, "each name is a field");
    assert_eq!(bundled(serde_json::json!({"type": "survey", "iface": "wlo1", "entries": [stored]}))["entries"][0], entry);
}

/// The bundle copy, without its time, of the station line with the keys `kept` and `left_out`. Each key is a field.
fn kept_by_the_bundle(kept: &serde_json::Value, left_out: &serde_json::Value) -> serde_json::Value {
    let mut line = kept.clone();
    line.as_object_mut().unwrap().extend(left_out.as_object().unwrap().clone());
    let rec: Record = serde_json::from_value(line.clone()).unwrap();
    assert_eq!(serde_json::to_value(rec).unwrap(), line, "each name is a field");
    let mut seen = bundled(line);
    seen.as_object_mut().unwrap().remove("ts");
    seen
}
