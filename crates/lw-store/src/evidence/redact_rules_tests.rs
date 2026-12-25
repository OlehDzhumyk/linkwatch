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
        json!({"kind": "public_addr", "iface": "eth0", "source": "upnp", "hash": "a1b2c3d4", "class": "private"}),
        json!({"kind": "evidence_level", "level": "basic", "configured": "basic", "why": "start"}),
    ];
    for event in rows {
        assert_eq!(bundled(event.clone()), json!({"ts": TS, "type": event["kind"]}));
    }
}

/// Task 0827: after a start of the computer nothing checks the gap against a clock step. The bundle says so
/// without the boot ids.
#[test]
fn a_bundle_says_when_the_gap_of_a_restart_is_not_checked() {
    let rows = [
        ("one boot", json!({"gap_s": 20.0, "boot_id": "b1", "prev_boot_id": "b1"}), json!({"gap_s": 20.0})),
        ("another boot", json!({"gap_s": 20.0, "boot_id": "b2", "prev_boot_id": "b1"}), json!({"gap_s": 20.0, "gap_unchecked": true})),
        ("no heartbeat", json!({"gap_s": 20.0, "boot_id": "b2"}), json!({"gap_s": 20.0, "gap_unchecked": true})),
        (
            "boots without a name",
            json!({"gap_s": 20.0, "boot_id": "unknown", "prev_boot_id": "unknown"}),
            json!({"gap_s": 20.0, "gap_unchecked": true}),
        ),
        ("no gap", json!({"boot_id": "b2", "prev_boot_id": "b1"}), json!({})),
    ];
    for (row, mut line, mut want) in rows {
        (line["kind"], line["version"]) = ("start".into(), "1.0.0".into());
        (want["ts"], want["type"], want["version"]) = (TS.into(), "start".into(), "1.0.0".into());
        assert_eq!(bundled(line), want, "{row}");
    }
}

/// Task 0667: the bundle says which reader did not work, that the router set its counters back, and how good
/// the clock is. It does not say how much data the home moved.
#[test]
fn a_bundle_has_the_reader_states_and_no_raw_total_of_the_router() {
    let reader = json!({"kind": "reader_state", "reader": "dns_servers", "iface": "wlo1", "state": "failed", "why": "unreadable",
        "changes": 3, "since": "2026-03-01T11:59:00Z", "left_out_ipv6": 2, "left_out_port": 0});
    let mut want = reader.clone();
    (want["type"], want["ts"]) = (want["kind"].take(), TS.into());
    want.as_object_mut().unwrap().remove("kind");
    assert_eq!(bundled(reader), want);

    let router = json!({"type": "router", "wan_rx_mbps": 1.5, "wan_rx_bytes": 987_650_000_123_u64, "wan_tx_bytes": 876_540_000_321_u64,
        "wan_rx_pkts": 765_430_000_213_u64, "wan_tx_pkts": 654_320_000_132_u64,
        "counter_reset": true, "no_rate": {"tx_mbps": "host_slept", "rx_pps": "of a newer version"}});
    let causes = json!({"tx_mbps": "host_slept", "rx_pps": "other"});
    assert_eq!(bundled(router), json!({"ts": TS, "type": "router", "wan_rx_mbps": 1.5, "counter_reset": true, "no_rate": causes}));
    let host = json!({"type": "host", "clock_synced": true, "clock_offset_ms": -0.25, "clock_max_error_ms": 12.5});
    let mut want = host.clone();
    (want["ts"], want["wifi_power_save"]) = (TS.into(), json!({}));
    assert_eq!(bundled(host), want);
}

/// Task 0650: the bundle has the change of the transmit watchdog, why it is not known, and what 0 can say. It has no
/// raw total, as for the router.
#[test]
fn a_bundle_has_the_transmit_watchdog_without_its_total() {
    let link = |watchdog: Value| {
        let line = json!({"type": "counters", "secs": 10.0, "links": [{"iface": "eth0", "tx_watchdog": watchdog}], "host": {},
            "not_seen": ["eth0:tx_watchdog"]});
        let got = bundled(line);
        assert_eq!(got["not_seen"], json!(["eth0:tx_watchdog"]));
        got["links"][0]["tx_watchdog"].clone()
    };
    let grew = json!({"queues": 4, "total": 977, "grew": 2, "why": "queues_changed", "meaning": "counts"});
    assert_eq!(link(grew), json!({"queues": 4, "grew": 2, "why": "queues_changed", "meaning": "counts"}));
    let none = json!({"queues": 4, "total": 0, "grew": 0, "meaning": "not_known"});
    assert_eq!(link(none), json!({"queues": 4, "grew": 0, "meaning": "not_known"}));
}

/// Task 0649: the bundle says what the kernel saw on the radio link, and which notices are missing.
#[test]
fn a_bundle_has_the_radio_notices_with_their_counts() {
    let rows = [
        json!({"kind": "radio_notice", "notice": "packet_loss", "iface": "wlo1", "packets": 50}),
        json!({"kind": "radio_notice", "notice": "gap", "iface": "wlo1", "of": "beacon_loss", "lost": 7}),
        json!({"kind": "radio_notice", "notice": "gap"}),
    ];
    for event in rows {
        let mut want = event.clone();
        (want["type"], want["ts"]) = (want["kind"].take(), TS.into());
        want.as_object_mut().unwrap().remove("kind");
        assert_eq!(bundled(event), want);
    }
}

/// Task 0751: a tick says if another program scanned, and how IPv6 was, with roles for addresses.
#[test]
fn a_sample_has_the_foreign_scan_and_the_state_of_ipv6_without_an_address() {
    let sample = |link: Value, more: Value| {
        let mut s = json!({"type": "sample", "iface": "wlo1", "role": "wifi", "link": link, "net": {"ok": 0, "of": 3},
            "rx_delta": null, "tx_delta": null, "state": "ok", "speedtest_active": false, "overrun": false});
        s.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        bundled(s)
    };
    let link = json!({"present": true, "up": true, "carrier": true, "ipv4": null, "prefix_len": null, "gateway": null,
        "rx_bytes": 1, "tx_bytes": 2});
    let mut link6 = link.clone();
    (link6["ipv6"], link6["gateway6"], link6["ipv6_dad_failed"]) = (ADDR6.into(), "fe80::7".into(), true.into());

    let got = sample(link6, json!({"scan_external": true, "state6": "isp_down"}));
    assert_eq!((&got["scan_external"], &got["state6"]), (&json!(true), &json!("isp_down")));
    let l = &got["link"];
    assert_eq!((&l["ipv6"], &l["gateway6"], &l["ipv6_dad_failed"]), (&json!("self"), &json!("gateway"), &json!(true)));

    // `false` is an answer; an absent value stays absent.
    assert_eq!(sample(link.clone(), json!({"scan_external": false}))["scan_external"], json!(false));
    let got = sample(link, json!({}));
    for (part, key) in [(&got, "scan_external"), (&got, "state6"), (&got["link"], "ipv6"), (&got["link"], "gateway6")] {
        assert_eq!(part.get(key), None, "{key}");
    }
    assert_eq!(got["link"].get("ipv6_dad_failed"), None);
}

/// Task 0751: the sources that a read did not see are codes; a text that is no code of ours is `other`.
#[test]
fn the_sources_that_were_not_seen_are_codes() {
    let counters = |not_seen: Value| {
        bundled(json!({"type": "counters", "secs": 60.0, "links": [{"iface": "wlo1"}, {"iface": "eth0"}], "host": {},
            "not_seen": not_seen}))
    };
    let got = counters(json!(["eth0", "wlo1:pcie_errors", "rfkill", ADDR, ADDR6, "wlan7:duplex", format!("wlo1:{ADDR}")]));
    assert_eq!(got["not_seen"], json!(["eth0", "wlo1:pcie_errors", "rfkill", "other", "other", "other", "other"]));
    assert_eq!(counters(json!([])).get("not_seen"), None);
}

/// Task 0687: a guest reads the bundle too, so it has only the path of what the router says.
#[test]
fn a_bundle_has_only_the_path_of_the_facts_of_the_router() {
    let line = json!({"kind": "router_facts", "iface": "eth0", "nat": false, "connection": "bridged", "idle_disconnect_s": 0,
        "port_rules": 64, "port_rules_at_least": true, "ipv6_firewall": false, "ipv6_pinholes": true,
        "restart_number": 1_772_366_400, "no_value": {"outside_addr": "refused"}});
    assert_eq!(bundled(line), json!({"ts": TS, "type": "router_facts", "iface": "eth0"}));
}

/// Task 0668: a refusal is a role and two ICMP numbers, so the bundle has it whole; and the count of the answers to
/// another echo.
#[test]
fn a_bundle_has_the_refusal_of_a_probe_and_the_wrong_answers() {
    let refused = json!({"by": "isp_hop", "icmp_type": 3, "code": 1});
    let lost = json!({"ok": false, "rtt_ms": null, "err": "timeout", "refused": refused});
    let sample = json!({"type": "sample", "iface": "wlo1", "role": "wifi", "link": null, "gw": lost, "isp": lost,
        "net": {"ok": 0, "of": 3}, "rx_delta": null, "tx_delta": null, "state": "ok", "speedtest_active": false, "overrun": false});
    let got = bundled(sample);
    assert_eq!((&got["gw"]["refused"], &got["isp"]["refused"]), (&refused, &refused));
    // A role of a newer version.
    let newer = json!({"type": "sample", "iface": "wlo1", "role": "wifi", "link": null, "gw": {"ok": false, "rtt_ms": null,
        "err": "timeout", "refused": {"by": ADDR, "icmp_type": 3, "code": 1}}, "net": {"ok": 0, "of": 3}, "rx_delta": null,
        "tx_delta": null, "state": "ok", "speedtest_active": false, "overrun": false});
    assert_eq!(bundled(newer)["gw"]["refused"]["by"], json!("other"));
    let counters = json!({"type": "counters", "secs": 10.0, "links": [], "host": {}, "echo_wrong_token": 4,
        "echo_late_unwatched": 9});
    let got = bundled(counters);
    assert_eq!((&got["echo_wrong_token"], &got["echo_late_unwatched"]), (&json!(4), &json!(9)));
}

/// Task 0668: the detail of an echo is numbers and a place in the config, so the bundle has each field.
#[test]
fn a_bundle_has_the_echo_events_whole() {
    let rows = [
        json!({"kind": "late_reply", "iface": "wlo1", "probe": "internet6", "index": 2, "tick": "2026-03-01T11:59:58Z",
        "rtt_ms": 1312.5, "left_out": 7}),
        json!({"kind": "reply_ttl", "iface": "wlo1", "probe": "gw", "index": 0, "tick": "2026-03-01T11:58:00Z", "ttl": 63, "before": 64, "left_out": 3}),
    ];
    for event in rows {
        let mut want = event.clone();
        (want["type"], want["ts"]) = (want["kind"].take(), TS.into());
        want.as_object_mut().unwrap().remove("kind");
        assert_eq!(bundled(event), want);
    }
}
