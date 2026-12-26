//! The guest copy of a stored line (`api::guest_view`, task 0486): one row per hard case. The
//! owner gets the line as stored; a guest gets no address of a lease, a trace, a link or the ISP hop.

use crate::Role;
use crate::api::guest_names::Reader;
use crate::api::guest_view::{for_role, sample_for};
use crate::model::{
    DhcpLeaseEvent, Envelope, EventKind, HostRole, IfaceRole, LeaseField, LeaseHost, LeaseInfo, LeaseSource, Link6, LinkState,
    NetworkFingerprint, Record, RouterSample,
};

const RESOLVER: [u8; 4] = [9, 9, 9, 9];
const SERVER: [u8; 4] = [8, 8, 4, 4];
const ISP_HOP: [u8; 4] = [8, 8, 8, 8];
const V6: &str = "2001:db8:5::10";
const GW6: &str = "fe80::1";
const GW: [u8; 4] = [10, 77, 0, 1];
const GW_MAC: &str = "02:00:00:00:00:cc";
const BSSID_A: &str = "02:00:00:00:00:aa";
const BSSID_B: &str = "02:00:00:00:00:bb";
const HOST4: [u8; 4] = [192, 0, 2, 10];
/// Invented addresses in a place for a name or a code.
const PLANTED4: &str = "192.0.2.7";
const PLANTED6: &str = "2001:db8::7";
const TRACED: [u8; 4] = [198, 51, 100, 7];

/// A guest of a service that knows no place.
fn guest() -> Reader {
    Reader::Guest(Default::default())
}

fn network_ids() -> NetworkFingerprint {
    NetworkFingerprint {
        gateway_ip: Some(GW.into()),
        gateway_mac: Some(GW_MAC.into()),
        subnet: Some("10.77.0.0/24".into()),
        bssids: vec![BSSID_A.into()],
        isp_hop: None,
    }
}

fn env(kind: EventKind) -> Envelope {
    Envelope {
        v: 1,
        run: "r".into(),
        seq: 1,
        ts: chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        mono_ns: 0,
        rec: Record::Event(kind),
    }
}

fn public(a: [u8; 4]) -> LeaseHost {
    LeaseHost { role: HostRole::Public, addr: Some(a.into()) }
}

fn role(role: HostRole) -> LeaseHost {
    LeaseHost { role, addr: None }
}

fn lease(server: LeaseHost, dns: Vec<LeaseHost>, prev_server: Option<LeaseHost>) -> EventKind {
    let info = LeaseInfo {
        source: LeaseSource::Networkd,
        server: Some(server),
        dns,
        start: None,
        lease_s: Some(60),
        renew_s: None,
        rebind_s: None,
    };
    let changed = prev_server.map(|_| vec![LeaseField::Server]).unwrap_or_default();
    EventKind::DhcpLease(DhcpLeaseEvent { iface: "wlo1".into(), lease: Some(info), changed, prev_server, not_seen: None })
}

fn with_v6() -> LinkState {
    let v6 = Link6 { ipv6: Some(V6.parse().unwrap()), ipv6_dad_failed: true, gateway6: Some(GW6.parse().unwrap()) };
    LinkState { v6, ..Default::default() }
}

/// A link with an IPv4 address and a gateway (task 0540 f1).
fn with_v4() -> LinkState {
    LinkState { ipv4: Some(HOST4.into()), prefix_len: Some(24), gateway: Some(GW.into()), ..Default::default() }
}

fn trace_to(target: [u8; 4]) -> EventKind {
    EventKind::PathTrace(crate::model::PathTrace {
        iface: "wlo1".into(),
        trigger: crate::model::TraceTrigger::Incident,
        onset: None,
        state: None,
        target: target.into(),
        stop: crate::model::TraceStop::Silent,
        duration_ms: 5,
        hops: Vec::new(),
        error: None,
    })
}

fn public_addr(hash: &str) -> EventKind {
    EventKind::PublicAddr(crate::model::PublicAddrEvent {
        iface: "wlo1".into(),
        source: crate::model::PublicAddrSource::Stun,
        hash: hash.into(),
        class: crate::model::PublicAddrClass::Cgnat,
    })
}

fn json(e: &Envelope) -> String {
    serde_json::to_string(e).unwrap()
}

fn addr(a: [u8; 4]) -> String {
    std::net::Ipv4Addr::from(a).to_string()
}

/// Each row: the line, and the texts a guest must not see.
fn hidden_rows() -> Vec<(&'static str, EventKind, Vec<String>)> {
    let mut rows = vec![
        ("a lease with no DNS", lease(public(SERVER), vec![], None), vec![addr(SERVER)]),
        ("a lease whose DNS is the gateway", lease(role(HostRole::Gateway), vec![role(HostRole::Gateway)], None), vec![]),
        (
            "a public resolver of the lease",
            lease(role(HostRole::Gateway), vec![role(HostRole::Gateway), public(RESOLVER)], None),
            vec![addr(RESOLVER)],
        ),
        ("a new server: the server before", lease(role(HostRole::Lan), vec![], Some(public(SERVER))), vec![addr(SERVER)]),
        (
            "IPv6 of a link change",
            EventKind::LinkChange { iface: "wlo1".into(), from: LinkState::default(), to: with_v6() },
            vec![V6.into(), GW6.into()],
        ),
        (
            "IPv4 and the gateway of a link change (task 0540 f1)",
            EventKind::LinkChange { iface: "wlo1".into(), from: LinkState::default(), to: with_v4() },
            vec![addr(HOST4), addr(GW)],
        ),
        ("the target of a trace (task 0540 f10)", trace_to(TRACED), vec![addr(TRACED)]),
        (
            "the ISP hop of the network",
            EventKind::NetworkInfo { fingerprint: NetworkFingerprint { isp_hop: Some(ISP_HOP.into()), ..Default::default() } },
            vec![addr(ISP_HOP)],
        ),
        // Task 0486 r3 (f2, owner decision "strip now"): the BSSIDs and the gateway of an event.
        (
            "the gateway and the BSSIDs of the network",
            EventKind::NetworkInfo { fingerprint: network_ids() },
            vec![addr(GW), GW_MAC.into(), BSSID_A.into()],
        ),
        // Task 0486 r3 f1: free text that names the ISP hop, the gateway or its MACs.
        (
            "the ISP hop of a note",
            EventKind::Note { text: format!("isp hop {} (was None)", addr(ISP_HOP)) },
            vec![addr(ISP_HOP), "isp hop".into()],
        ),
        (
            "the gateway and its MACs of a security event",
            EventKind::Security {
                detector: "gateway_mac_change".into(),
                severity: "high".into(),
                iface: Some("wlo1".into()),
                detail: format!("gateway {} MAC changed from {GW_MAC} to {BSSID_A}", addr(GW)),
            },
            vec![addr(GW), GW_MAC.into(), BSSID_A.into()],
        ),
        // Task 0491: free text of the kernel and of an error keeps its words, not its addresses.
        (
            "the MAC of a host alert",
            EventKind::HostAlert {
                alert: crate::model::HostAlertKind::DriverReset,
                detail: format!("wlo1: reset by {GW_MAC}"),
                iface: Some("wlo1".into()),
                cause: None,
            },
            vec![GW_MAC.into()],
        ),
        (
            "the address of a task error",
            EventKind::TaskRestart { task: "wlo1 probe".into(), error: format!("connect {}:53 refused", addr(GW)) },
            vec![addr(GW)],
        ),
        // Task 0751 (review 0750 f3): the hash names one public address, so a guest could compare two.
        ("the hash of the public address", public_addr("0123456789abcdef"), vec!["0123456789abcdef".into()]),
    ];
    rows.extend(wifi_rows());
    rows
}

/// The BSSIDs of Wi-Fi events (task 0486 r3 f2), rows of [`hidden_rows`].
fn wifi_rows() -> Vec<(&'static str, EventKind, Vec<String>)> {
    vec![
        (
            "the BSSIDs of a roam",
            EventKind::Roam { iface: "wlo1".into(), from_bssid: Some(BSSID_A.into()), to_bssid: Some(BSSID_B.into()), not_before: None },
            vec![BSSID_A.into(), BSSID_B.into()],
        ),
        (
            "the BSSID of a reconnect",
            EventKind::Reconnect { iface: "wlo1".into(), bssid: Some(BSSID_A.into()), not_before: None },
            vec![BSSID_A.into()],
        ),
        (
            "the BSSID of a Wi-Fi disconnect",
            EventKind::WifiDisconnect {
                iface: "wlo1".into(),
                bssid: Some(BSSID_B.into()),
                reason_code: Some(3),
                reason: None,
                by_ap: Some(true),
                timed_out: false,
            },
            vec![BSSID_B.into()],
        ),
    ]
}

/// The owner gets every line as stored; a guest gets none of the texts of its row.
#[test]
fn a_guest_gets_no_address_of_a_lease_a_link_or_the_isp_hop() {
    for (case, kind, hidden) in hidden_rows() {
        let e = env(kind);
        assert_eq!(*for_role(&e, &Reader::Owner), e, "{case}: the owner gets the line as stored");
        let owner = json(&e);
        let seen = for_role(&e, &guest());
        let text = json(&seen);
        for h in &hidden {
            assert!(owner.contains(h.as_str()), "{case}: the owner gets {h}: {owner}");
            assert!(!text.contains(h.as_str()), "{case}: a guest got {h}: {text}");
        }
        assert!(
            text.contains("wlo1") || matches!(seen.rec, Record::Event(EventKind::NetworkInfo { .. } | EventKind::Note { .. })),
            "{case}: the rest stays: {text}"
        );
        if hidden.is_empty() {
            assert_eq!(*seen, e, "{case}: nothing to hide, the line as stored");
        }
    }
}

/// The roles of a lease stay for a guest; only the addresses go.
#[test]
fn a_guest_keeps_the_roles_of_a_lease() {
    let e = env(lease(public(SERVER), vec![role(HostRole::Gateway), public(RESOLVER)], Some(public(RESOLVER))));
    let seen = for_role(&e, &guest());
    let want = env(lease(role(HostRole::Public), vec![role(HostRole::Gateway), role(HostRole::Public)], Some(role(HostRole::Public))));
    assert_eq!(*seen, want);
}

/// The last sample of a path: a guest gets no IPv6 address; the flag of a failed DAD stays. The
/// IPv4 address and the gateway become `0.0.0.0` (task 0540 f1): "has an address" stays.
#[test]
fn a_guest_gets_the_last_sample_without_ipv6_addresses() {
    let mut s = crate::demo::sample("wlo1", IfaceRole::Wifi);
    s.link = Some(LinkState { v6: with_v6().v6, ..with_v4() });
    assert_eq!(sample_for(&s, Role::Owner), None, "the owner: as stored");
    let seen = sample_for(&s, Role::View).expect("a copy for a guest");
    let link = seen.link.expect("a read link");
    assert_eq!(link.v6, Link6 { ipv6: None, ipv6_dad_failed: true, gateway6: None });
    let none = std::net::Ipv4Addr::UNSPECIFIED;
    assert_eq!((link.ipv4, link.prefix_len, link.gateway), (Some(none), Some(24), Some(none)));
    s.link = Some(LinkState::default());
    let seen = sample_for(&s, Role::View).and_then(|c| c.link).map_or((None, None), |l| (l.ipv4, l.gateway));
    assert_eq!(seen, (None, None), "no address stays no address");
    (s.link, s.rx_delta) = (None, None);
    let seen = sample_for(&s, Role::View).map(|c| (c.link, c.rx_delta));
    assert!(seen.is_none_or(|s| s == (None, None)), "a link that nobody read stays not read, not \"no link\"");
}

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

/// Task 0677: the new counters are changes without a name or an address, so a guest gets them, 0 also.
#[test]
fn a_guest_keeps_the_small_values_of_the_host() {
    let host = serde_json::json!({"softnet_time_squeeze": 4, "cpu_full_stall_us": 0, "io_full_stall_us": 12, "memory_full_stall_us": 13,
        "icmp6_in_errors": 0, "udp6_in_errors": 22, "udp6_rcvbuf_errors": 23, "ip6_in_discards": 24, "ip6_out_discards": 25,
        "ip6_out_no_routes": 26});
    let sources: Vec<&String> = host.as_object().unwrap().keys().collect();
    let line = serde_json::json!({"host": host, "not_seen": sources});
    let e = Envelope { rec: Record::Counters(serde_json::from_value(line.clone()).unwrap()), ..env(EventKind::Unknown) };
    let got: serde_json::Value = serde_json::from_str(&json(&for_role(&e, &guest()))).unwrap();
    assert_eq!((&got["host"], &got["not_seen"]), (&line["host"], &line["not_seen"]));
}

/// Task 0683: changes, levels and codes of the whole host, without a name, an address or a raw total: a guest gets each
/// one, 0 also.
#[test]
fn a_guest_keeps_the_packets_the_sockets_and_the_settings() {
    let mut line: serde_json::Value = serde_json::from_str(
        r#"{
        "type": "counters", "secs": 10.0, "host": {},
        "links": [{"iface": "eth0", "packets": {"tx_packets": 0, "rx_multicast": 2}, "igmp": {"groups": 3, "querier": "v2"}}],
        "packets": {
            "ip_in_discards": 0, "ip_out_discards": 11, "ip_out_no_routes": 12, "ip_in_hdr_errors": 13, "ip_in_no_routes": 14,
            "ip_in_csum_errors": 15, "ip_in_ce_pkts": 16, "ip_in_mcast_pkts": 17, "ip_in_bcast_pkts": 18,
            "icmp_in_dest_unreachs": 19, "icmp_in_time_excds": 20, "icmp_in_param_probs": 21, "icmp_in_src_quenchs": 22,
            "icmp_in_redirects": 23, "icmp_out_dest_unreachs": 24, "icmp_out_time_excds": 25, "icmp_out_param_probs": 26,
            "icmp_out_src_quenchs": 27, "icmp_out_redirects": 28, "udp_in_errors": 29, "udp_no_ports": 30, "udp_sndbuf_errors": 31,
            "udp_in_csum_errors": 32, "tcp_out_segs": 33, "tcp_in_segs": 34, "tcp_attempt_fails": 35, "tcp_estab_resets": 36,
            "tcp_out_rsts": 37, "tcp_curr_estab": 38, "tcp_timeouts": 39, "tcp_syn_retrans": 40, "tcp_lost_retransmit": 41,
            "tcp_listen_drops": 42, "tcp_backlog_drop": 43, "tcp_rcvq_drop": 44, "tcp_abort_on_timeout": 45,
            "tcp_abort_on_memory": 46, "tcp_out_of_order": 47
        },
        "sockets": {
            "sockets_used": 0, "tcp_inuse": 61, "tcp_orphan": 62, "tcp_tw": 63, "tcp_alloc": 64, "tcp_mem_pages": 65,
            "udp_inuse": 66, "udp_mem_pages": 67, "tcp6_inuse": 68, "udp6_inuse": 69, "conntrack_count": 70, "conntrack_max": 71
        },
        "tcp_settings": {"tcp_congestion": "cubic", "tcp_ecn": 2, "tcp_rmem": [1, 2, 3], "tcp_wmem": [4, 5, 6], "tcp_mem": [7, 8, 9]}
    }"#,
    )
    .unwrap();
    // Each name of a new field is a source of `not_seen` too.
    let group = |v: &serde_json::Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect() };
    let link = ["eth0:tx_packets", "eth0:rx_multicast", "eth0:igmp"].map(String::from).to_vec();
    line["not_seen"] = serde_json::json!([group(&line["packets"]), group(&line["sockets"]), group(&line["tcp_settings"]), link].concat());
    let e = Envelope { rec: serde_json::from_value(line.clone()).unwrap(), ..env(EventKind::Unknown) };
    assert_eq!(serde_json::to_value(&e.rec).unwrap(), line, "the test names each field that the record has");
    assert_eq!(serde_json::to_value(&for_role(&e, &guest()).rec).unwrap(), line);
}

/// Task 0684: a guest gets each share, change and level of the host, 0 also.
#[test]
fn a_guest_keeps_what_the_host_did() {
    let mut line: serde_json::Value = serde_json::from_str(
        r#"{
        "type": "counters", "secs": 10.0, "host": {},
        "links": [{"iface": "eth0", "interrupts": {"count": 0, "busiest_cpu": 11, "busiest_pct": 12.5}}],
        "cpu": {
            "cpu_busiest_pct": 0.0, "cpu_irq_pct": 1.5, "cpu_softirq_pct": 2.5, "cpu_iowait_pct": 3.5, "cpu_steal_pct": 4.5,
            "procs_running": 0, "procs_blocked": 6, "net_softirqs": 7, "net_softirqs_busiest_pct": 8.5, "irq_stall_us": 9
        },
        "own": {"own_cpu_ms": 0, "own_cpu_wait_us": 21, "own_forced_switches": 22, "own_rss_kb": 23},
        "system": {
            "secs": 60.0, "cpu_governor": "schedutil", "cpu_idle_exit_us": 31, "swap_total_kb": 32, "swap_used_kb": 0,
            "disk_reads": 33, "disk_read_ms": 34, "disk_writes": 35, "disk_write_ms": 36, "fs_errors": 37
        },
        "virtual_machine": false
    }"#,
    )
    .unwrap();
    // Each value but two is a source of `not_seen` too.
    let groups = ["cpu", "own", "system"];
    let mut names: Vec<String> = groups.iter().flat_map(|g| line[*g].as_object().unwrap().keys().cloned()).collect();
    names.retain(|n| n != "net_softirqs_busiest_pct" && n != "secs");
    names.extend(["eth0:interrupts", "virtual_machine"].map(String::from));
    line["not_seen"] = serde_json::json!(names);
    let e = Envelope { rec: serde_json::from_value(line.clone()).unwrap(), ..env(EventKind::Unknown) };
    assert_eq!(serde_json::to_value(&e.rec).unwrap(), line, "the test names each field that the record has");
    // A raw total is for the owner.
    line["system"].as_object_mut().unwrap().remove("fs_errors");
    assert_eq!(serde_json::to_value(&for_role(&e, &guest()).rec).unwrap(), line);
}

/// Task 0650: a guest sees the change of the transmit watchdog and its limits, never the raw total.
#[test]
fn a_guest_gets_the_watchdog_without_its_total() {
    use crate::model::{LinkCounters, RunCounters, TxWatchdog, WatchdogMeaning, WatchdogWhy};
    let line = |total| {
        let w = TxWatchdog { queues: 4, total, grew: Some(2), why: Some(WatchdogWhy::QueuesChanged), meaning: WatchdogMeaning::Counts };
        let link = LinkCounters { iface: "eth0".into(), tx_errors: Some(3), tx_watchdog: Some(w), ..Default::default() };
        Envelope { rec: Record::Counters(RunCounters { links: vec![link], ..Default::default() }), ..env(EventKind::Unknown) }
    };
    assert_eq!(*for_role(&line(Some(977)), &Reader::Owner), line(Some(977)), "the owner gets the line as stored");
    assert_eq!(*for_role(&line(Some(977)), &guest()), line(None));
}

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

/// Task 0491: the form rule of free text. The rows of each form are the table of
/// `lw_model::mask_text` (task 0492); this one pins that the guest view reads the guest audience.
#[test]
fn the_form_rule_hides_addresses_macs_and_ssids() {
    let raw = "gw 192.0.2.1 mac:02:aa:bb:cc:dd:ee on wlo1 at 10:00:05 ssid=Flat";
    assert_eq!(crate::api::guest_view::scrub_text(raw), "gw [hidden] mac:[hidden] on wlo1 at 10:00:05 ssid=[hidden]");
}

/// Task 0491: a JSON value gets the form rule on every string, and an object key that is an
/// address goes with its value.
#[test]
fn the_form_rule_reaches_every_string_and_drops_address_keys() {
    let mut v = serde_json::json!({ "isp_hop": "203.0.113.1", "n": 3, "list": [{ "t": "dns 9.9.9.9" }], "203.0.113.9": { "q": 1 } });
    crate::api::guest_view::scrub_value(&mut v);
    assert_eq!(v, serde_json::json!({ "isp_hop": "[hidden]", "n": 3, "list": [{ "t": "dns [hidden]" }] }));
}

/// Task 0527 (review 0518 r1 f1): a key made from a MAC-form interface name stays under its alias;
/// a key that holds private data goes, also when an interface name stands in it; a plain name
/// stays; a name in a string value and in a key gets the same alias.
#[test]
fn the_form_rule_renames_a_mac_form_key_and_drops_a_private_one() {
    let mut v = serde_json::json!({
        "wlx00c0ca123456": { "iface": "wlx00c0ca123456 lost link" },
        "wlo1": 1,
        "eth0": 2,
        "enx00e04c680001 02:aa:bb:cc:dd:ee": 3,
        "203.0.113.9": 4,
    });
    crate::api::guest_view::scrub_value(&mut v);
    assert_eq!(v, serde_json::json!({ "wifi-usb": { "iface": "wifi-usb lost link" }, "wlo1": 1, "eth0": 2 }));
}

/// Task 0527: the alias rule of the live routes changes a MAC-form name and nothing else: the
/// subnet and the other private-looking values of the status stay (the form rule is not used there).
#[test]
fn the_alias_rule_changes_only_mac_form_names_in_keys_and_strings() {
    let mut v = serde_json::json!({
        "ifaces": { "wlx00c0ca123456": { "name": "wlx00c0ca123456", "n": 3 }, "wlo1": { "name": "wlo1" } },
        "network": { "subnet": "10.77.0.0/24" },
        "list": ["enx00e04c680001", "wwx0a1b2c3d4e5f: down", "wlx00c0ca1234567"],
    });
    crate::api::guest_view::alias_names(&mut v);
    let want = serde_json::json!({
        "ifaces": { "wifi-usb": { "name": "wifi-usb", "n": 3 }, "wlo1": { "name": "wlo1" } },
        "network": { "subnet": "10.77.0.0/24" },
        "list": ["eth-usb", "wwan-usb: down", "wlx00c0ca1234567"],
    });
    assert_eq!(v, want);
}

/// A router that says all it can.
fn router_facts() -> crate::model::RouterFactsEvent {
    use crate::model::{NoFactCause, NoFacts, RouterConnection, RouterFactsEvent};
    RouterFactsEvent {
        iface: Some("eth0".into()),
        nat: Some(true),
        connection: Some(RouterConnection::Routed),
        idle_disconnect_s: Some(0),
        port_rules: Some(64),
        port_rules_at_least: true,
        ipv6_firewall: Some(false),
        ipv6_pinholes: Some(true),
        restart_number: Some(7),
        no_value: NoFacts { outside_addr: Some(NoFactCause::Refused), ..Default::default() },
    }
}

/// Task 0687: a guest gets the path only: no hash, no count of open ports, no state of the firewall, no restart
/// number, and not which of them the router has.
#[test]
fn a_guest_gets_nothing_of_what_the_router_says() {
    let mine = Some("eth0".to_string());
    let facts = env(EventKind::RouterFacts(router_facts()));
    assert_eq!(*for_role(&facts, &Reader::Owner), facts);
    assert_eq!(
        *for_role(&facts, &guest()),
        env(EventKind::RouterFacts(crate::model::RouterFactsEvent { iface: mine, ..Default::default() }))
    );

    let mut outside = public_addr("0123456789abcdef");
    let EventKind::PublicAddr(p) = &mut outside else { unreachable!() };
    p.source = crate::model::PublicAddrSource::Upnp;
    assert!(!json(&for_role(&env(outside), &guest())).contains("0123456789abcdef"));
}

/// Review 0687 f1: the bundle of an outage, as the store writes it, has only the path of the event for a guest and
/// for the owner.
#[tokio::test]
async fn an_evidence_bundle_has_only_the_path_of_what_the_router_says() {
    use super::guest_routes::{FREE, body, fixture, meta};
    use crate::store::{evidence, synth::SynthSession};
    const ID: &str = "20260302T120000Z_Qfree_nook";
    let f = fixture().await;
    let data = f.state.data_dir.clone();
    let written = tokio::task::spawn_blocking(move || {
        let onset: chrono::DateTime<chrono::Utc> = "2026-03-02T12:02:00Z".parse().unwrap();
        let mut meta = meta(FREE);
        (meta.session, meta.started) = (ID.into(), onset - chrono::TimeDelta::seconds(120));
        let mut s = SynthSession::create(&data, &meta, meta.started).unwrap();
        s.write(onset, vec![Record::Event(EventKind::RouterFacts(router_facts()))]);
        s.finish().unwrap();
        let end = onset + chrono::TimeDelta::seconds(60);
        let t = evidence::Trigger {
            kind: crate::model::EvidenceKind::Outage,
            onset,
            end,
            paths: vec!["eth0".into()],
            network_caused: Some(true),
            live: None,
        };
        evidence::write_bundle_for_test(&data.join(ID), &t, end + chrono::TimeDelta::hours(1)).unwrap();
    });
    written.await.unwrap();
    for role in [Role::Owner, Role::View, Role::Anonymous] {
        let reader = Reader::of(&f.state, role).await;
        let (code, bundle) =
            body(&f.state, role, &format!("/api/sessions/{}/evidence/outage-20260302T120200Z", reader.session_id(ID))).await;
        assert_eq!(code, 200, "{role:?}: {bundle}");
        let text = bundle.to_string();
        assert!(text.contains(r#""type":"router_facts""#), "{role:?}: {text}");
        for key in ["nat", "connection", "idle_disconnect_s", "port_rules", "ipv6_firewall", "ipv6_pinholes", "restart_number", "no_value"]
        {
            assert!(!text.contains(&format!("\"{key}")), "{role:?} {key}: {text}");
        }
    }
}

/// Task 0668: a refusal of a probe has a role and no address, so a guest gets it as stored.
#[test]
fn a_guest_gets_the_refusal_of_a_probe() {
    use crate::model::{ProbeRefusal, ProbeResult, RefusedBy};
    let probe = |by| Some(ProbeResult { refused: Some(ProbeRefusal { by, icmp_type: 3, code: 1 }), ..ProbeResult::fail("timeout") });
    let mut s = crate::demo::sample("wlo1", IfaceRole::Wifi);
    (s.gw, s.isp, s.v6.gw6) = (probe(RefusedBy::Own), probe(RefusedBy::Gateway), probe(RefusedBy::Private));
    let e = Envelope { rec: Record::Sample(s.clone()), ..env(EventKind::Unknown) };
    let Record::Sample(seen) = for_role(&e, &guest()).into_owned().rec else { panic!("a sample") };
    assert_eq!((seen.gw, seen.isp, seen.v6.gw6), (s.gw, s.isp, s.v6.gw6));
}
