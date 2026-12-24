//! The bundle rules field by field (task 0751): what a line keeps, and that no free text brings an
//! address into the bundle. The addresses are invented (documentation ranges).

use super::redact_tests::bundled;
use serde_json::{Value, json};

const TS: &str = "2026-03-01T12:00:00.000Z";
const ADDR: &str = "192.0.2.7";
const ADDR6: &str = "2001:db8::7";

/// Each free text and free key: the copy has the typed fields and not the text (review 0750 f2).
#[test]
fn no_free_text_brings_an_address_into_the_bundle() {
    let text = format!("connect {ADDR}:53 via {ADDR6} refused");
    let rows = [
        (
            json!({"kind": "task_restart", "task": "wlo1 probe", "error": text}),
            json!({"ts": TS, "type": "task_restart", "task": "wlo1 probe"}),
        ),
        (
            json!({"kind": "host_alert", "alert": "driver_reset", "detail": text, "iface": "wlo1", "cause": "gone"}),
            json!({"ts": TS, "type": "host_alert", "alert": "driver_reset", "iface": "wlo1", "cause": "gone"}),
        ),
        (
            json!({"kind": "security", "detector": "rogue_gateway", "severity": "high", "detail": text}),
            json!({"ts": TS, "type": "security", "detector": "rogue_gateway", "severity": "high"}),
        ),
        (json!({"kind": "note", "text": text}), json!({"ts": TS, "type": "note"})),
        (json!({"kind": "stop", "reason": text}), json!({"ts": TS, "type": "stop"})),
        (
            json!({"type": "host", "clock_synced": true, "wifi_power_save": {"wlo1": true, (ADDR): true, (ADDR6): false}}),
            json!({"ts": TS, "type": "host", "clock_synced": true, "wifi_power_save": {"wlo1": true}}),
        ),
    ];
    for (event, want) in rows {
        assert_eq!(bundled(event), want);
    }
}

/// Review 0750 f4: the harmless fields stay in the copy. The text of the reason and the SSID do not.
#[test]
fn a_disconnect_keeps_its_reason_code_and_a_station_its_signal() {
    let disconnect = json!({"kind": "wifi_disconnect", "iface": "wlo1", "bssid": "02:00:00:00:00:aa", "reason_code": 3,
        "reason": ADDR, "by_ap": true, "timed_out": true});
    let want = json!({"ts": TS, "type": "wifi_disconnect", "iface": "wlo1", "bssid": "ap1", "reason_code": 3, "by_ap": true,
        "timed_out": true});
    assert_eq!(bundled(disconnect), want);

    let shown: Value = json!({"iface": "wlo1", "connected": true, "freq_mhz": 5180, "channel": 36, "width_mhz": 80, "signal_dbm": -61,
        "signal_avg_dbm": -62, "tx_bitrate_mbps": 433.3, "rx_bitrate_mbps": 390.0, "tx_retries": 5, "tx_failed": 1,
        "beacon_loss": 2, "connected_s": 77, "power_save": false});
    let (mut station, mut want) = (shown.clone(), shown);
    (station["type"], station["bssid"], station["ssid"]) = ("wifi".into(), "02:00:00:00:00:aa".into(), "PlantedHomeNet".into());
    (want["type"], want["bssid"], want["ts"]) = ("wifi".into(), "ap1".into(), TS.into());
    assert_eq!(bundled(station), want);
}

/// The kinds that the bundle does not carry: the line says that there was one, and no more.
#[test]
fn a_kind_that_the_bundle_does_not_carry_keeps_its_time_and_name() {
    let rows = [
        json!({"kind": "public_addr", "iface": "wlo1", "source": "wan_ip", "hash": "a1b2c3d4", "class": "public"}),
        json!({"kind": "evidence_level", "level": "basic", "configured": "basic", "why": "start"}),
    ];
    for event in rows {
        assert_eq!(bundled(event.clone()), json!({"ts": TS, "type": event["kind"]}));
    }
}
