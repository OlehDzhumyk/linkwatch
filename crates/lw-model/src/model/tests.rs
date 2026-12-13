use super::*;

/// A fixed time with nanoseconds (crates/lw-model/clippy.toml bans the clock, also in tests).
fn t0() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp(1_764_000_000, 123_456_789).unwrap()
}

#[test]
fn old_host_alert_json_still_parses() {
    let line = r#"{"kind":"host_alert","alert":"driver_reset","detail":"wlo1: kernel ifindex changed 2 -> 5"}"#;
    let ev: EventKind = serde_json::from_str(line).unwrap();
    let EventKind::HostAlert { alert, detail, iface, cause } = ev else { panic!("wrong kind") };
    assert_eq!(alert, HostAlertKind::DriverReset);
    assert_eq!((iface.as_deref(), cause), (None, None), "an old line has no iface and no cause");
    assert_eq!(host_alert_iface(iface.as_deref(), &detail), Some("wlo1"));
    let unknown: EventKind = serde_json::from_str(r#"{"kind":"host_alert","alert":"future_thing","detail":"x"}"#).unwrap();
    assert!(matches!(unknown, EventKind::HostAlert { alert: HostAlertKind::Other, .. }));
    let new = EventKind::host_alert(HostAlertKind::DriverReset, "d", Some("wlo1"));
    let json = serde_json::to_string(&new).unwrap();
    assert!(json.contains(r#""alert":"driver_reset""#) && json.contains(r#""iface":"wlo1""#));
    let no_iface = serde_json::to_string(&EventKind::host_alert(HostAlertKind::HighCpu, "d", None)).unwrap();
    assert!(!no_iface.contains("iface") && !no_iface.contains("cause"), "{no_iface}");
}

/// Task 0219 r3 f1: the four host-state kinds of part a are a record only; they must not change
/// the canary health until part b. The same for the weak `driver_reset_soft` of task 0220 r1 f1 (an
/// AP reboot gives it at the end of a real outage). An unknown future kind stays a canary fact.
#[test]
fn only_the_kinds_of_part_a_stay_out_of_the_canary_health() {
    use HostAlertKind::*;
    let rows = [
        (HighCpu, true),
        (LowMemory, true),
        (DriverReset, true),
        (WifiPowerSave, true),
        (Undervoltage, true),
        (ThermalThrottle, true),
        (ClockUnsynced, true),
        (DriverResetSoft, false),
        (Other, true),
        (AcPowerLost, false),
        (AcPowerBack, false),
        (VpnUp, false),
        (VpnDown, false),
    ];
    for (kind, want) in rows {
        assert_eq!(kind.affects_canary(), want, "{}", kind.as_str());
    }
}

/// Task 0334: the cause of a driver reset is an optional stored field, added only.
#[test]
fn host_alert_cause_round_trips_and_old_lines_read_as_before() {
    for (cause, text) in [(HostAlertCause::Gone, "gone"), (HostAlertCause::IndexChange, "index_change")] {
        let ev =
            EventKind::HostAlert { alert: HostAlertKind::DriverReset, detail: "d".into(), iface: Some("wlo1".into()), cause: Some(cause) };
        let json = serde_json::to_string(&ev).unwrap();
        assert!(json.contains(&format!(r#""cause":"{text}""#)), "{json}");
        assert_eq!(serde_json::from_str::<EventKind>(&json).unwrap(), ev);
    }
    let future = r#"{"kind":"host_alert","alert":"driver_reset","detail":"d","cause":"future_thing"}"#;
    let ev: EventKind = serde_json::from_str(future).unwrap();
    assert!(matches!(ev, EventKind::HostAlert { cause: Some(HostAlertCause::Other), .. }), "{ev:?}");
}

#[test]
fn wan_down_matches_upnp_values_case_insensitively() {
    let mk = |wan: Option<&str>, phy: Option<&str>| RouterSample {
        wan_status: wan.map(Into::into),
        phy_status: phy.map(Into::into),
        ..Default::default()
    };
    assert!(!mk(None, None).wan_down());
    assert!(!mk(Some("Connected"), Some("Up")).wan_down());
    assert!(!mk(Some("connected"), Some("UP")).wan_down());
    assert!(mk(Some("Disconnected"), Some("Up")).wan_down());
    assert!(mk(Some("Connecting"), None).wan_down());
    assert!(mk(Some("Connected"), Some("Down")).wan_down());
    assert!(mk(None, Some("Initializing")).wan_down());
    assert!(mk(None, Some("Unavailable")).wan_down());
}

#[test]
fn as_str_matches_serde_names() {
    use PathState::*;
    for p in [Ok, Degraded, LinkDown, NoIp, LanDown, IspDown, WanDown, DnsDown, PathState::Unknown] {
        assert_eq!(serde_json::to_value(p).unwrap(), p.as_str());
    }
    use Verdict::*;
    for v in [
        AllOk,
        WifiProblem,
        WiredProblem,
        RouterProblem,
        LineProblem,
        InternetProblem,
        UpstreamProblem,
        Dns,
        Mixed,
        SinglePath,
        Verdict::Unknown,
    ] {
        assert_eq!(serde_json::to_value(v).unwrap(), v.as_str());
    }
}

#[test]
fn envelope_roundtrip_is_flat_and_tagged() {
    let e = Envelope {
        v: SCHEMA_VERSION,
        run: "r1".into(),
        seq: 7,
        ts: t0(),
        mono_ns: 1,
        rec: Record::Event(EventKind::Note { text: "hi".into() }),
    };
    let s = serde_json::to_string(&e).unwrap();
    assert!(s.contains("\"type\":\"event\""));
    assert!(s.contains("\"kind\":\"note\""));
    let back: Envelope = serde_json::from_str(&s).unwrap();
    assert_eq!(back, e);
}

#[test]
fn unknown_kinds_from_newer_versions_still_parse() {
    let s = r#"{"v":1,"run":"r","seq":1,"ts":"2026-01-01T00:00:00Z","mono_ns":0,"type":"event","kind":"from_the_future","x":1}"#;
    let e: Envelope = serde_json::from_str(s).unwrap();
    assert_eq!(e.rec, Record::Event(EventKind::Unknown));
    let s = r#"{"v":1,"run":"r","seq":2,"ts":"2026-01-01T00:00:00Z","mono_ns":0,"type":"future_metric","cpu":3}"#;
    let e: Envelope = serde_json::from_str(s).unwrap();
    assert_eq!(e.rec, Record::Unknown);
}

#[test]
fn host_and_new_events_roundtrip() {
    let mut ps = BTreeMap::new();
    ps.insert("wlo1".into(), false);
    let h = HostSample {
        cpu_pct: Some(12.5),
        load1: Some(0.25),
        mem_used_pct: Some(40.0),
        mem_avail_mb: Some(2048),
        disk_free_bytes: Some(10_000_000),
        temp_c: Some(45.2),
        rpi_throttled: Some(0),
        throttled: false,
        clock_synced: Some(true),
        wifi_power_save: ps,
        on_battery: Some(true),
        power_profile: Some("low-power".into()),
        tunnel_up: Some(true),
        vpn_default_route: Some(false),
    };
    let rec = Record::Host(h.clone());
    assert_eq!(rec.stream(), Stream::Host);
    let env = Envelope { v: SCHEMA_VERSION, run: "r1".into(), seq: 1, ts: t0(), mono_ns: 10, rec };
    let s = serde_json::to_string(&env).unwrap();
    assert!(s.contains("\"type\":\"host\""));
    let back: Envelope = serde_json::from_str(&s).unwrap();
    assert_eq!(back, env);

    for ev in [
        EventKind::WifiDisconnect {
            iface: "wlo1".into(),
            bssid: Some("02:00:00:00:00:01".into()),
            reason_code: Some(4),
            reason: Some("inactivity".into()),
            by_ap: Some(true),
            timed_out: false,
        },
        EventKind::host_alert(HostAlertKind::Undervoltage, "0x1", None),
        EventKind::Security {
            detector: "gateway_mac_change".into(),
            severity: "high".into(),
            iface: Some("wlo1".into()),
            detail: "mac changed".into(),
        },
        EventKind::NetworkInfo {
            fingerprint: NetworkFingerprint {
                gateway_ip: Some(Ipv4Addr::new(192, 168, 0, 1)),
                gateway_mac: Some("02:00:00:00:00:04".into()),
                subnet: Some("192.168.0.0/24".into()),
                bssids: vec!["02:00:00:00:00:05".into()],
                isp_hop: Some(Ipv4Addr::new(198, 51, 100, 1)),
            },
        },
    ] {
        let e = Envelope { v: SCHEMA_VERSION, run: "r".into(), seq: 2, ts: t0(), mono_ns: 0, rec: Record::Event(ev) };
        let json = serde_json::to_string(&e).unwrap();
        assert_eq!(serde_json::from_str::<Envelope>(&json).unwrap(), e);
    }
    assert_eq!(wifi_band(2437), "2.4 GHz");
    assert_eq!(wifi_band(5180), "5 GHz");
    assert_eq!(wifi_band(5955), "6 GHz");
    assert_eq!(wifi_band(900), "other");
}

#[test]
fn router_sample_roundtrip_on_host_stream() {
    let r = RouterSample {
        source: Some("upnp_igd".into()),
        model: Some("Example GW".into()),
        wan_access: Some("Ethernet".into()),
        phy_status: Some("Up".into()),
        wan_status: Some("Connected".into()),
        last_error: None,
        uptime_s: Some(3600),
        link_down_mbps: Some(100.0),
        link_up_mbps: Some(100.0),
        wan_rx_mbps: None,
        wan_tx_mbps: None,
        wan_rx_pps: Some(120.5),
        wan_tx_pps: Some(40.2),
        bytes_saturated: true,
    };
    let rec = Record::Router(r);
    assert_eq!(rec.stream(), Stream::Host);
    let env = Envelope { v: SCHEMA_VERSION, run: "r1".into(), seq: 9, ts: t0(), mono_ns: 10, rec };
    let s = serde_json::to_string(&env).unwrap();
    assert!(s.contains("\"type\":\"router\""));
    assert_eq!(serde_json::from_str::<Envelope>(&s).unwrap(), env);
}

#[test]
fn lan_sample_roundtrip_on_host_stream() {
    let l = LanSample { iface: "eth0".into(), prefix_len: Some(24), probed: 253, ping_alive: 5, arp_alive: 11, unique_seen: 14 };
    let rec = Record::Lan(l);
    assert_eq!(rec.stream(), Stream::Host);
    let env = Envelope { v: SCHEMA_VERSION, run: "r1".into(), seq: 10, ts: t0(), mono_ns: 20, rec };
    let s = serde_json::to_string(&env).unwrap();
    assert!(s.contains("\"type\":\"lan\""));
    assert_eq!(serde_json::from_str::<Envelope>(&s).unwrap(), env);
}

/// Task 0219: an old line has none of the new fields; the new alert names keep their JSON strings.
#[test]
fn an_old_host_line_loads_and_the_new_alert_names_are_pinned() {
    let h: HostSample = serde_json::from_str(r#"{"cpu_pct":1.0,"throttled":false}"#).unwrap();
    assert_eq!((h.on_battery, h.power_profile, h.tunnel_up, h.vpn_default_route), (None, None, None, None));
    assert_eq!(serde_json::to_string(&HostSample::default()).unwrap(), "{}", "an unknown value is not written");
    for (kind, name) in [
        (HostAlertKind::AcPowerLost, "ac_power_lost"),
        (HostAlertKind::AcPowerBack, "ac_power_back"),
        (HostAlertKind::VpnUp, "vpn_up"),
        (HostAlertKind::VpnDown, "vpn_down"),
    ] {
        assert_eq!(serde_json::to_string(&kind).unwrap(), format!("\"{name}\""));
        assert_eq!(kind.as_str(), name);
    }
}
