//! The guest copy of the records: tables with rows of more than one group.

use super::*;

/// Task 0486 r2 (f4, owner decision "strip now"): the `/api/live` feed sends every stored record.
/// A guest gets no SSID, BSSID, router model or DNS server address; the rest of the line stays.
#[test]
fn a_guest_gets_no_network_name_router_model_or_dns_server_of_a_record() {
    use crate::model::{ProbeResult, ScanBss, ScanReport, WifiStation};
    const MODEL: &str = "RT-PLANTED-9";
    let mut s = crate::demo::sample("wlo1", IfaceRole::Wifi);
    s.dns = Some(ProbeResult::ok(5.0).from_server(RESOLVER.into()));
    let near = ScanBss { bssid: "02:00:00:00:00:bb".into(), ssid: Some("planted-near".into()), freq_mhz: 2412, ..Default::default() };
    let wifi = WifiStation {
        iface: "wlo1".into(),
        ssid: Some("planted-ssid".into()),
        bssid: Some("02:00:00:00:00:aa".into()),
        ..Default::default()
    };
    // Task 0540 f10: a speed server on the LAN, by its address.
    let speed = crate::model::SpeedResult {
        iface: "wlo1".into(),
        url: "http://192.0.2.20:8080/10MB.bin".into(),
        err: Some("connect 192.0.2.20:8080 refused".into()),
        tcp: Some(crate::model::SpeedTcp { out_of_order: 71, segments_in: 48_123, pmtu: 1492, ..Default::default() }),
        ..Default::default()
    };
    let rows: Vec<(&str, Record, Vec<&str>)> = vec![
        ("the DNS server of a sample", Record::Sample(s.clone()), vec!["9.9.9.9"]),
        ("the server of a speed test", Record::Speed(speed), vec!["192.0.2.20", "\"tcp\"", "segments_in", "48123", "1492"]),
        ("the network of a station", Record::Wifi(wifi), vec!["planted-ssid", "02:00:00:00:00:aa"]),
        (
            "the networks of a scan",
            Record::Scan(ScanReport { iface: "wlo1".into(), bss: vec![near], fresh: true, reason: None }),
            vec!["planted-near", "02:00:00:00:00:bb"],
        ),
        (
            "the router model",
            Record::Router(RouterSample { model: Some(MODEL.into()), uptime_s: Some(7), ..Default::default() }),
            vec![MODEL],
        ),
        (
            "the volume of the home (tasks 0667, 0824)",
            Record::Router(RouterSample {
                wan_rx_bytes: Some(987_650_000_123),
                wan_tx_bytes: Some(876_540_000_321),
                wan_rx_pkts: Some(765_430_000_213),
                wan_tx_pkts: Some(654_320_000_132),
                uptime_s: Some(7),
                ..Default::default()
            }),
            vec![
                "987650000123",
                "876540000321",
                "765430000213",
                "654320000132",
                "wan_rx_bytes",
                "wan_tx_bytes",
                "wan_rx_pkts",
                "wan_tx_pkts",
            ],
        ),
        (
            "the texts of the router",
            Record::Router(router_texts([PLANTED4, PLANTED6, "02:00:00:00:00:cc", "via 192.0.2.44 refused"])),
            vec![PLANTED4, PLANTED6, "02:00:00:00:00:cc", "192.0.2.44"],
        ),
        // Task 0751: a map with free keys and a list of free texts. An address goes; the paths and the codes stay.
        ("the keys of the power save map", Record::Host(power_save_of([PLANTED4, PLANTED6, "wlo1"])), vec![PLANTED4, PLANTED6]),
        (
            "the sources that a read did not see",
            Record::Counters(not_seen_of([PLANTED4, "[2001:db8::7]:duplex", "wlo1:duplex"])),
            vec![PLANTED4, PLANTED6],
        ),
    ];
    for (case, rec, hidden) in rows {
        let e = Envelope { rec, ..env(EventKind::Unknown) };
        assert_eq!(*for_role(&e, &Reader::Owner), e, "{case}: the owner gets the line as stored");
        let owner = json(&e);
        let text = json(&for_role(&e, &guest()));
        for h in hidden {
            assert!(owner.contains(h) && !text.contains(h), "{case}: a guest got {h}: {text}");
        }
        assert!(text.contains("wlo1") || text.contains("\"uptime_s\":7"), "{case}: the rest stays: {text}");
    }
    let seen = sample_for(&s, Role::View).expect("a copy for a guest");
    assert_eq!(seen.dns.map(|d| (d.ok, d.server)), Some((true, None)), "the last sample of a path");
}

/// The physical link, the connection, the access type and the last error of a router.
fn router_texts(texts: [&str; 4]) -> RouterSample {
    let [phy_status, wan_status, wan_access, last_error] = texts.map(|t| Some(t.to_string()));
    RouterSample { phy_status, wan_status, wan_access, last_error, uptime_s: Some(7), ..Default::default() }
}

fn power_save_of(names: [&str; 3]) -> crate::model::HostSample {
    crate::model::HostSample { wifi_power_save: names.map(|n| (n.to_string(), true)).into(), ..Default::default() }
}

fn not_seen_of(sources: [&str; 3]) -> crate::model::RunCounters {
    crate::model::RunCounters { not_seen: sources.map(String::from).into(), ..Default::default() }
}

/// Task 0751: the check of the free keys, the sources and the router texts takes nothing from the
/// values that a session has. A MAC-form name stays here; [`crate::api::guest_view::alias_names`] gives it its alias.
#[test]
fn a_guest_keeps_the_interface_names_the_source_codes_and_the_router_states() {
    // The words of the UPnP WAN services.
    let states = [
        ["Up", "Connected", "Ethernet", "ERROR_ISP_TIME_OUT"],
        ["Down", "Disconnected", "DSL", "ERROR_NO_CARRIER"],
        ["Initializing", "Connecting", "Cable", "ERROR_IP_CONFIGURATION"],
        ["Unavailable", "PendingDisconnect", "POTS", "ERROR_NOT_ENABLED_FOR_INTERNET"],
        ["Up", "Unconfigured", "Ethernet", "ERROR_UNKNOWN"],
        ["Up", "Disconnecting", "Ethernet", "ERROR_USER_DISCONNECT"],
    ];
    let usual = [
        Record::Host(power_save_of(["wlo1", "wlx00c0ca123456", "eth0:1"])),
        Record::Counters(not_seen_of(["rfkill", "wlx00c0ca123456:duplex", "eth0.7:pcie_errors"])),
        // Task 0668: counts, and a target by its place in the config.
        Record::Counters(crate::model::RunCounters { echo_wrong_token: Some(4), echo_late_unwatched: Some(9), ..Default::default() }),
        Record::Event(EventKind::LateReply(crate::model::LateReply {
            iface: "wlo1".into(),
            probe: crate::model::EchoKind::Internet,
            index: 2,
            tick: chrono::DateTime::UNIX_EPOCH,
            rtt_ms: 1312.5,
            left_out: Some(7),
        })),
        Record::Event(EventKind::ReplyTtl(crate::model::ReplyTtl {
            iface: "wlo1".into(),
            probe: crate::model::EchoKind::Gw,
            index: 0,
            tick: chrono::DateTime::UNIX_EPOCH,
            ttl: 63,
            before: Some(64),
            left_out: Some(3),
        })),
        // Task 0667: codes and counts; a guest sees what was not read.
        Record::Event(EventKind::ReaderState(crate::model::ReaderStateEvent {
            reader: crate::model::ReaderName::DnsServers,
            iface: None,
            state: crate::model::ReaderState::On,
            why: None,
            changes: Some(2),
            since: Some(chrono::DateTime::UNIX_EPOCH),
            left_out_ipv6: Some(1),
            left_out_port: Some(0),
        })),
        // Task 0649: codes and counts of the radio link; the kernel's address is never stored.
        Record::Event(EventKind::RadioNotice(crate::model::RadioNoticeEvent {
            notice: crate::model::RadioNotice::Gap,
            iface: Some("wlo1".into()),
            packets: Some(50),
            of: Some(crate::model::RadioNotice::PacketLoss),
            lost: Some(3),
        })),
        Record::Router(RouterSample {
            counter_reset: Some(true),
            no_rate: crate::model::NoRates { rx_mbps: Some(crate::model::NoRateCause::HostSlept), ..Default::default() },
            ..Default::default()
        }),
        // Task 0677: codes and a time of a connection, without the name or the address of the access point.
        Record::Event(EventKind::Manager(crate::model::ManagerEvent {
            iface: Some("wlo1".into()),
            auth_status: Some(1),
            assoc_status: Some(17),
            roam_ms: Some(84),
            ..crate::model::ManagerEvent::new(crate::model::ManagerSource::WpaSupplicant, crate::model::ManagerChange::ConnectStatus)
        })),
    ];
    for rec in usual.into_iter().chain(states.map(|s| Record::Router(router_texts(s)))) {
        let e = Envelope { rec, ..env(EventKind::Unknown) };
        assert_eq!(*for_role(&e, &guest()), e);
    }
}
