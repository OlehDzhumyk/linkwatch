//! The guest copy of the records of the radio.

use super::*;

/// Task 0685: a guest sees the state of the radio link and no new total of the traffic. Each new field is in one of the two lists.
#[test]
fn a_guest_gets_the_radio_facts_without_the_totals() {
    let class = serde_json::json!({"be": 911, "bk": 0, "vi": 912, "vo": 913, "other": 914});
    let totals = serde_json::json!({"tx_packets": 921, "rx_packets": 922, "tx_bytes": 923, "rx_bytes": 924, "tx_class_frames": class,
        "tx_class_retries": class, "tx_class_failed": class, "tx_airtime_us": 925, "rx_airtime_us": 926});
    let kept = serde_json::json!({"iface": "wlo1", "connected": true, "tx_retries": 5, "rx_mcs": 9, "rx_nss": 2, "rx_rate_width_mhz": 80,
        "rx_guard_ns": 800, "chain_signal_avg_dbm": [-50, -53], "wmm": true, "mfp": false, "short_slot": true, "dtim_period": 2,
        "ack_signal_avg_dbm": -51, "beacon_signal_avg_dbm": -52});
    let mut stored = kept.clone();
    stored.as_object_mut().unwrap().extend(totals.as_object().unwrap().clone());
    let station: crate::model::WifiStation = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(serde_json::to_value(&station).unwrap(), stored, "each name of the lists is a field");
    let e = Envelope { rec: Record::Wifi(station), ..env(EventKind::Unknown) };
    assert_eq!(*for_role(&e, &Reader::Owner), e, "the owner gets the line as stored");
    let Record::Wifi(seen) = &for_role(&e, &guest()).rec else { panic!("a station") };
    assert_eq!(serde_json::to_value(seen).unwrap(), kept);
}

/// Task 0685: a guest sees the shares of the channel, and of a survey only the values of before.
#[test]
fn a_guest_gets_the_channel_shares_without_the_new_totals() {
    let seen = |line: &serde_json::Value| -> serde_json::Value {
        let rec: Record = serde_json::from_value(line.clone()).unwrap();
        assert_eq!(serde_json::to_value(&rec).unwrap(), *line, "each name is a field");
        let e = Envelope { rec, ..env(EventKind::Unknown) };
        assert_eq!(*for_role(&e, &Reader::Owner), e, "the owner gets the line as stored");
        serde_json::to_value(&for_role(&e, &guest()).rec).unwrap()
    };
    let load = serde_json::json!({"type": "channel_load", "iface": "wlo1", "freq_mhz": 5180, "busy_pct": 9.0, "rx_pct": 4.0,
        "tx_pct": 1.0, "interval_ms": 10_000, "ext_busy_pct": 3.0, "bss_rx_pct": 2.0});
    assert_eq!(seen(&load), load);
    let survey = |entry: serde_json::Value| serde_json::json!({"type": "survey", "iface": "wlo1", "entries": [entry]});
    let old = serde_json::json!({"freq_mhz": 5180, "in_use": true, "active_ms": 9, "busy_ms": 8, "rx_ms": 7, "tx_ms": 6});
    let mut stored = old.clone();
    let new = serde_json::json!({"ext_busy_ms": 5, "bss_rx_ms": 4, "scan_ms": 3});
    stored.as_object_mut().unwrap().extend(new.as_object().unwrap().clone());
    assert_eq!(seen(&survey(stored)), survey(old));
}
