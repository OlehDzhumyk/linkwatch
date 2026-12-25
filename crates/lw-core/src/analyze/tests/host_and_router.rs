//! Observer incidents, Wi-Fi statistics, host traffic, router and LAN telemetry.
use super::*;

#[test]
fn fs_a13_observer_incidents_excluded_and_disconnect_reason_recorded() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..100 {
        let t = t0 + Duration::seconds(i);
        // Scan-induced 4s outage (observer) at i=20..24.
        let mut r = samp("wlo1", IfaceRole::Wifi, if (20..24).contains(&i) { PathState::LanDown } else { PathState::Ok }, 3.0);
        if let Record::Sample(s) = &mut r
            && (20..24).contains(&i)
        {
            s.scan_active = true;
        }
        a.push(&env(t, r));
        // Real network outage at i=60..66.
        let w2 = if (60..66).contains(&i) { PathState::LinkDown } else { PathState::Ok };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, w2, 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    a.push(&env(
        t0 + Duration::seconds(60),
        Record::Event(EventKind::WifiDisconnect {
            iface: "wlo1".into(),
            bssid: Some("02:00:00:00:00:01".into()),
            reason_code: Some(4),
            reason: Some("inactivity".into()),
            by_ap: Some(true),
            timed_out: false,
        }),
    ));
    let r = a.finish(&[]);
    assert_eq!(r.observer_incidents, 1, "{r:#?}");
    assert_eq!(r.network_incidents, 1, "{r:#?}");
    assert_eq!(r.incidents.get("wifi_problem"), Some(&1));
    let wlo1 = r.ifaces.iter().find(|i| i.iface == "wlo1").unwrap();
    assert_eq!(wlo1.episodes, 1, "observer scan must be excluded from IfaceReport.episodes");
    assert_eq!(wlo1.ticks, 196);
    assert!((wlo1.down_s - 6.0).abs() < 0.01);
    // 200 pushed wlo1 ticks total (2 per second in the loop): 4 scan ticks excluded -> 196 effective ticks, 6 real bad ticks.
    assert!((wlo1.availability_pct - (190.0 / 196.0 * 100.0)).abs() < 0.05, "avail={}", wlo1.availability_pct);
    let net_ep = r.episodes.iter().find(|e| e.origin == IncidentOrigin::Network).unwrap();
    assert!(net_ep.context.iter().any(|c| c.contains("reason 4 inactivity, by AP")), "{:?}", net_ep.context);
}

#[test]
fn fs_a17_per_band_stats_retry_rates_and_security() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..40 {
        let t = t0 + Duration::seconds(i);
        let freq = if i < 20 { 2437 } else { 5180 };
        let mut rec = samp("wlo1", IfaceRole::Wifi, if i == 10 { PathState::LanDown } else { PathState::Ok }, 4.0);
        if let Record::Sample(s) = &mut rec {
            s.freq_mhz = Some(freq);
        }
        a.push(&env(t, rec));
    }
    // Retries across 20 s, including a counter reset in the middle.
    for (sec, retries, failed) in [(0, 100, 0), (10, 200, 2), (20, 50, 1)] {
        a.push(&env(
            t0 + Duration::seconds(sec),
            Record::Wifi(WifiStation {
                iface: "wlo1".into(),
                connected: true,
                freq_mhz: Some(5180),
                channel: Some(36),
                tx_retries: Some(retries),
                tx_failed: Some(failed),
                power_save: Some(true),
                ..Default::default()
            }),
        ));
    }
    a.push(&env(
        t0 + Duration::seconds(5),
        Record::Event(EventKind::Security {
            detector: "evil_twin".into(),
            severity: "medium".into(),
            iface: Some("wlo1".into()),
            detail: "unknown BSSID".into(),
        }),
    ));
    let r = a.finish(&[]);
    assert_eq!(r.ifaces[0].bands.len(), 2);
    assert_eq!(r.ifaces[0].tx_failed_total, 3);
    assert!(r.ifaces[0].retry_rate_per_min.unwrap() > 400.0);
    assert_eq!(r.security_events.len(), 1);
    assert!(r.observer_findings.iter().any(|f| f.contains("power-save")));
    assert!(r.findings.iter().any(|f| f.contains("per-band Wi-Fi comparison")));
}

#[test]
fn throttling_driver_reset_and_corroborated_outage_attribution() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..150 {
        let t = t0 + Duration::seconds(i);
        let w_bad = (20..25).contains(&i) || (60..66).contains(&i) || (100..105).contains(&i);
        let e_bad = (60..66).contains(&i);
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, if w_bad { PathState::WanDown } else { PathState::Ok }, 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, if e_bad { PathState::WanDown } else { PathState::Ok }, 1.0)));
    }
    // Single-path throttling/undervoltage around i=20..25 -> Observer.
    a.push(&env(
        t0 + Duration::seconds(20),
        Record::Host(HostSample { throttled: true, temp_c: Some(96.0), rpi_throttled: Some(0x1), ..Default::default() }),
    ));
    a.push(&env(t0 + Duration::seconds(20), Record::Event(EventKind::host_alert(HostAlertKind::Undervoltage, "rpi_throttled=0x1", None))));
    // Corroborated dual-path WAN outage around i=60..66 while warm/throttled (not undervolt) -> stays Network!
    a.push(&env(t0 + Duration::seconds(62), Record::Host(HostSample { throttled: true, temp_c: Some(96.0), ..Default::default() })));
    // Unrelated eth0 driver_reset near i=100..105 must NOT mask wlo1 outage as Observer.
    a.push(&env(
        t0 + Duration::seconds(101),
        Record::Event(EventKind::host_alert(HostAlertKind::DriverReset, "eth0: kernel ifindex changed 2 -> 5", None)),
    ));
    let r = a.finish(&[]);
    assert_eq!(r.observer_incidents, 1, "{r:#?}");
    assert_eq!(r.network_incidents, 2, "{r:#?}");
    let wlo1 = r.ifaces.iter().find(|i| i.iface == "wlo1").unwrap();
    assert_eq!(wlo1.episodes, 2, "only the 2 real network episodes count");
    assert!(r.episodes.iter().any(|e| e.iface == "eth0" && e.origin == IncidentOrigin::Network));
}

#[test]
fn fs_a12_wifi_retry_rate_ignores_gaps_and_none_counters_and_backfills_band() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..30 {
        let t = t0 + Duration::seconds(i);
        let mut rec = samp("wlo1", IfaceRole::Wifi, if (10..15).contains(&i) { PathState::LinkDown } else { PathState::Ok }, 4.0);
        if let Record::Sample(s) = &mut rec {
            // During LinkDown, Sample.freq_mhz is None; should inherit previous 5180 MHz!
            s.freq_mhz = if (10..15).contains(&i) { None } else { Some(5180) };
        }
        a.push(&env(t, rec));
    }
    // Backwards clock step episode test: last_bad < start should clamp cleanly.
    a.push(&env(t0 + Duration::seconds(200), samp("wlo1", IfaceRole::Wifi, PathState::LanDown, 4.0)));
    a.push(&env(t0 + Duration::seconds(197), samp("wlo1", IfaceRole::Wifi, PathState::LanDown, 4.0)));

    // Wifi counters separated by 300 s (> 120 s) and None tx_retries: must not inflate rate or report Some(0.0).
    for (sec, r) in [(0, None), (300, None), (310, Some(50))] {
        a.push(&env(
            t0 + Duration::seconds(sec),
            Record::Wifi(WifiStation { iface: "wlo1".into(), connected: true, freq_mhz: Some(5180), tx_retries: r, ..Default::default() }),
        ));
    }
    let rep = a.finish(&[]);
    assert_eq!(rep.ifaces[0].retry_rate_per_min, None);
    let down_ep = rep.episodes.iter().find(|e| e.state == PathState::LinkDown).unwrap();
    assert_eq!(down_ep.band.as_deref(), Some("5 GHz"));
    assert!(rep.episodes.iter().all(|e| e.duration_s >= 1.0), "{:#?}", rep.episodes);
}

#[test]
fn congestion_airtime_and_router_telemetry_findings() {
    let mut a = Analyzer::new(Opts::default());
    // Daytime (12:00) and evening (20:00) in the session's time zone (UTC with default options).
    let day_t0 = Utc.with_ymd_and_hms(2026, 6, 15, 12, 0, 0).unwrap();
    let peak_t0 = Utc.with_ymd_and_hms(2026, 6, 15, 20, 0, 0).unwrap();

    for i in 0..20 {
        let t = day_t0 + Duration::seconds(i);
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    for i in 0..20 {
        let t = peak_t0 + Duration::seconds(i);
        let mut rec = samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.5);
        if let Record::Sample(s) = &mut rec {
            s.net.rtt_ms = Some(95.0);
        }
        a.push(&env(t, rec));
    }

    // Wi-Fi airtime saturation: 3 separated stalls with idle local link and busy channel.
    for s_idx in [0i64, 10, 20] {
        let t = day_t0 + Duration::seconds(s_idx);
        let mut rec = samp("wlo1", IfaceRole::Wifi, PathState::Ok, 240.0);
        if let Record::Sample(s) = &mut rec {
            s.rx_delta = Some(500);
            s.tx_delta = Some(500);
        }
        a.push(&env(t, rec));
        a.push(&env(
            t,
            Record::ChannelLoad(ChannelLoad {
                iface: "wlo1".into(),
                freq_mhz: 2437,
                busy_pct: 68.0,
                rx_pct: Some(48.0),
                tx_pct: Some(2.0),
                noise_dbm: None,
                interval_ms: 10_000,
                ..Default::default()
            }),
        ));
    }

    // Router telemetry samples with 1 uptime reset and 1 non-connected sample.
    for (i, up, st) in [(0, 5000, "Connected"), (15, 10, "Disconnected"), (30, 25, "Connected")] {
        a.push(&env(
            day_t0 + Duration::seconds(i),
            Record::Router(RouterSample {
                source: Some("upnp_igd".into()),
                model: Some("Example GW".into()),
                phy_status: Some("Up".into()),
                wan_status: Some(st.into()),
                uptime_s: Some(up),
                wan_rx_pps: Some(420.0),
                wan_tx_pps: Some(80.0),
                bytes_saturated: true,
                ..Default::default()
            }),
        ));
    }

    let rep = a.finish(&[]);
    let eth = rep.ifaces.iter().find(|i| i.iface == "eth0").unwrap();
    assert!(eth.peak_net_rtt_p95.unwrap() > 80.0);
    assert!(eth.offpeak_net_rtt_p95.unwrap() < 20.0);
    let wlo1 = rep.ifaces.iter().find(|i| i.iface == "wlo1").unwrap();
    assert_eq!(wlo1.wifi_airtime_congestion_stalls, 3);
    let rr = rep.router.as_ref().unwrap();
    assert_eq!(rr.uptime_resets, 1);
    assert_eq!(rr.wan_down_samples, 1);
    assert!(rep.findings.iter().any(|f| f.contains("shared-line/ISP congestion")), "{:?}", rep.findings);
    assert!(rep.findings.iter().any(|f| f.contains("Wi-Fi airtime saturation")), "{:?}", rep.findings);
    assert!(rep.findings.iter().any(|f| f.contains("WAN uptime reset")), "{:?}", rep.findings);
}

/// One Wi-Fi path (and a good cable when `cable`), 1 s ticks for 200 s. The `bad` ticks fail
/// with `state`; `speed` and `scan` are the ticks of the monitor's own speed test and scan. From
/// tick `run2` on, the samples belong to a new run.
#[test]
fn own_activity_and_the_scan_tail_make_observer_incidents() {
    use PathState::{DnsDown, WanDown};
    type Row = (&'static str, std::ops::Range<i64>, PathState, std::ops::Range<i64>, std::ops::Range<i64>, bool, i64, (u32, u32));
    const ONE_RUN: i64 = i64::MAX;
    let rows: [Row; 5] = [
        ("short failure during own speed test", 20..28, DnsDown, 18..27, 0..0, true, ONE_RUN, (1, 0)),
        // Task 0191: the radio comes back from the off-channel scan 1-3 s after the last scan tick.
        ("drop 2 s after the last scan tick", 107..108, WanDown, 0..0, 100..106, false, ONE_RUN, (1, 0)),
        ("control: the same drop 25 s after the scan", 130..131, WanDown, 0..0, 100..106, false, ONE_RUN, (0, 1)),
        // Task 0204 item 4: the 3 tail ticks explain 3 s of the 5 s drop, not 3 s plus the scan base.
        ("real 5 s drop that starts in the tail, cable good", 106..111, WanDown, 0..0, 100..106, true, ONE_RUN, (0, 1)),
        // Task 0204 item 3: a new run starts a new radio; the live classifier has no tail there.
        ("drop 2 s after a scan of the previous run", 107..108, WanDown, 0..0, 100..106, false, 106, (0, 1)),
    ];
    for (name, bad, state, speed, scan, cable, run2, (observer, network)) in rows {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let mut a = Analyzer::new(Opts::default());
        for i in 0..200 {
            let t = t0 + Duration::seconds(i);
            let mut r = samp("wlo1", IfaceRole::Wifi, if bad.contains(&i) { state } else { PathState::Ok }, 3.0);
            if let Record::Sample(s) = &mut r {
                s.speedtest_active = speed.contains(&i);
                s.scan_active = scan.contains(&i);
            }
            let run = if i >= run2 { "r2" } else { "r" };
            a.push(&Envelope { run: run.into(), ..env(t, r) });
            if cable {
                a.push(&Envelope { run: run.into(), ..env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)) });
            }
        }
        let r = a.finish(&[]);
        assert_eq!((r.observer_incidents, r.network_incidents), (observer, network), "{name}: {r:#?}");
    }
}

/// Task 0204 item 2: a slow tick in the scan tail is the radio coming back, not a network stall.
#[test]
fn a_slow_tick_in_the_scan_tail_is_not_a_stall() {
    for (name, slow, stalls) in [("slow tick 1 s after the scan", 106, 0), ("control: slow tick 30 s after the scan", 135, 1)] {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let mut a = Analyzer::new(Opts::default());
        for i in 0..200 {
            let mut r = samp("wlo1", IfaceRole::Wifi, PathState::Ok, if i == slow { 900.0 } else { 3.0 });
            if let Record::Sample(s) = &mut r {
                s.scan_active = (100..106).contains(&i);
            }
            a.push(&env(t0 + Duration::seconds(i), r));
        }
        let r = a.finish(&[]);
        assert_eq!(r.ifaces[0].stalls, stalls, "{name}: {:#?}", r.ifaces[0]);
    }
}

#[test]
fn dual_path_drop_during_own_speed_test_is_load_incident() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..60 {
        let t = t0 + Duration::seconds(i);
        let bad = (20..26).contains(&i);
        let st = if bad { PathState::WanDown } else { PathState::Ok };
        for (iface, role) in [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)] {
            let mut r = samp(iface, role, st, 3.0);
            if let Record::Sample(s) = &mut r
                && (18..27).contains(&i)
            {
                s.speedtest_active = true;
            }
            a.push(&env(t, r));
        }
    }
    let r = a.finish(&[]);
    assert_eq!(r.observer_incidents, 0, "{r:#?}");
    assert_eq!(r.load_incidents, 1, "{r:#?}");
    assert_eq!(r.network_incidents, 0, "{r:#?}");
    assert!(r.causes.is_empty(), "{r:#?}");
    assert!(!r.episodes.is_empty());
    assert!(r.episodes.iter().all(|ep| ep.origin == IncidentOrigin::Network && ep.speedtest_active && is_load_provoked(ep)));
    assert!(r.findings_msg.iter().any(|m| m.code == "f_load_incidents"));
}

/// The stronger WAN keys of (wlo1, eth0): gateway MAC hashes, public address hashes and class.
type WanKeys<'a> = ([Option<&'a str>; 2], [Option<&'a str>; 2], PublicAddrClass);

/// One minute of wlo1 and eth0 with a speed test on `tested` (18..27 s), the paths `drop` down
/// for 6 s inside it, eth0 behind `eth_gw`, and the WAN keys `keys` as events. Returns the
/// (load, network, observer) incident counts.
fn shared_wan_run(tested: &str, drop: &[&str], eth_gw: std::net::Ipv4Addr, keys: WanKeys) -> (u32, u32, u32) {
    shared_wan_run_of(Opts::default(), tested, drop, eth_gw, keys)
}

/// [`shared_wan_run`] of a session with the options `opts`.
fn shared_wan_run_of(opts: Opts, tested: &str, drop: &[&str], eth_gw: std::net::Ipv4Addr, keys: WanKeys) -> (u32, u32, u32) {
    let (macs, publics, class) = keys;
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(opts);
    for (k, iface) in ["wlo1", "eth0"].into_iter().enumerate() {
        if let Some(h) = macs[k] {
            let ev = RtnlEvent {
                family: Some(IpFamily::V4),
                gateway_mac_hash: Some(h.into()),
                ..RtnlEvent::new(RtnlChange::GatewayReachable, Some(iface))
            };
            a.push(&env(t0, Record::Event(EventKind::Rtnl(ev))));
        }
        if let Some(h) = publics[k] {
            let ev = PublicAddrEvent { iface: iface.into(), source: PublicAddrSource::Stun, hash: h.into(), class };
            a.push(&env(t0, Record::Event(EventKind::PublicAddr(ev))));
        }
    }
    let shared = std::net::Ipv4Addr::new(192, 0, 2, 1);
    for i in 0..60 {
        let t = t0 + Duration::seconds(i);
        for (iface, role, gw) in [("wlo1", IfaceRole::Wifi, shared), ("eth0", IfaceRole::Ethernet, eth_gw)] {
            let bad = drop.contains(&iface) && (20..26).contains(&i);
            let mut r = samp(iface, role, if bad { PathState::WanDown } else { PathState::Ok }, 3.0);
            if let Record::Sample(s) = &mut r {
                s.link.as_mut().expect("a read link").gateway = Some(gw);
                s.speedtest_active = iface == tested && (18..27).contains(&i);
            }
            a.push(&env(t, r));
        }
        if i == 27 {
            let res = SpeedResult { iface: tested.into(), bytes: 50_000_000, secs: 9.0, mbps: Some(90.0), ..Default::default() };
            a.push(&env(t, Record::Speed(res)));
        }
    }
    let r = a.finish(&[]);
    (r.load_incidents, r.network_incidents, r.observer_incidents)
}

/// Task 0541 (rule A15, audit f1): our speed test on one path loads the WAN that every path
/// behind the same gateway shares. A drop of the other path in the test is own load, not a
/// network fault. A path behind its own gateway (its own WAN) keeps a network incident.
/// Task 0544 (review 0541 f1, review 0544 f1): a stronger key than the gateway address decides
/// first. The public address (it names the WAN), then the gateway MAC hash (one run); the gateway
/// address only when neither key exists on both paths. Two routers at the same private default
/// address are two WANs; a repeater that rewrites the gateway MAC is still one WAN.
#[test]
fn a_speed_test_on_one_path_is_own_load_on_every_path_behind_the_same_gateway() {
    use std::net::Ipv4Addr;
    let shared = Ipv4Addr::new(192, 0, 2, 1);
    let own_wan = Ipv4Addr::new(198, 51, 100, 1);
    const NONE: WanKeys = ([None, None], [None, None], PublicAddrClass::Public);
    let mac = |a, b| ([Some(a), Some(b)], [None, None], PublicAddrClass::Public);
    /// (case, tested path, paths that drop, gateway of eth0, keys, (load, network, observer) incidents)
    type Case<'a> = (&'a str, &'a str, &'a [&'a str], Ipv4Addr, WanKeys<'a>, (u32, u32, u32));
    let cases: [Case; 11] = [
        ("Wi-Fi speed test, both drop", "wlo1", &["wlo1", "eth0"], shared, NONE, (1, 0, 0)),
        ("eth0 speed test, both drop", "eth0", &["wlo1", "eth0"], shared, NONE, (1, 0, 0)),
        ("Wi-Fi speed test, only eth0 drops 6 s", "wlo1", &["eth0"], shared, NONE, (0, 0, 1)),
        ("Wi-Fi speed test, eth0 has its own WAN", "wlo1", &["eth0"], own_wan, NONE, (0, 1, 0)),
        ("same gateway address, two routers (MAC differs)", "wlo1", &["eth0"], shared, mac("aa", "bb"), (0, 1, 0)),
        ("same gateway address, one router (MAC equal)", "wlo1", &["eth0"], shared, mac("aa", "aa"), (0, 0, 1)),
        (
            "same gateway address, public address differs",
            "wlo1",
            &["eth0"],
            shared,
            ([None, None], [Some("p1"), Some("p2")], PublicAddrClass::Public),
            (0, 1, 0),
        ),
        (
            "MAC on one path only: public address decides",
            "wlo1",
            &["eth0"],
            shared,
            ([Some("aa"), None], [Some("p1"), Some("p2")], PublicAddrClass::Public),
            (0, 1, 0),
        ),
        (
            "MAC differs, public address equal: one WAN (repeater with MAC translation)",
            "wlo1",
            &["eth0"],
            shared,
            ([Some("aa"), Some("bb")], [Some("p1"), Some("p1")], PublicAddrClass::Public),
            (0, 0, 1),
        ),
        (
            "stronger key on one path only: gateway address",
            "wlo1",
            &["eth0"],
            shared,
            ([Some("aa"), None], [None, Some("p2")], PublicAddrClass::Public),
            (0, 0, 1),
        ),
        (
            "CGNAT address is no key: gateway address",
            "wlo1",
            &["eth0"],
            shared,
            ([None, None], [Some("p1"), Some("p2")], PublicAddrClass::Cgnat),
            (0, 0, 1),
        ),
    ];
    for (case, tested, drop, eth_gw, keys, want) in cases {
        assert_eq!(shared_wan_run(tested, drop, eth_gw, keys), want, "{case}");
    }
}

/// Task 0648: a stored hash does not say which MAC it hides. A session that stored a router MAC which
/// names no router can have the hash of the same placeholder on each path: it is no shared router.
#[test]
fn the_hash_of_a_placeholder_mac_is_no_shared_router() {
    let own_wan = std::net::Ipv4Addr::new(198, 51, 100, 1);
    let equal: WanKeys = ([Some("aa"), Some("aa")], [None, None], PublicAddrClass::Public);
    let meta = |mac: Option<&str>, target: Option<&str>| -> SessionMeta {
        serde_json::from_value(serde_json::json!({
            "v": 1, "session": "s", "started": "2027-01-15T08:00:00Z", "host": "h", "version": "1.1.1", "config": {},
            "network": {"gateway_mac": mac},
            "targets": [{"iface": "eth0", "role": "ethernet", "gateway_mac": target}],
        }))
        .unwrap()
    };
    const HIDDEN: Option<&str> = Some("02:00:00:00:00:00");
    const REAL: Option<&str> = Some("02:11:22:33:44:55");
    // (case, the session, (load, network, observer) incidents): only eth0 drops, in a Wi-Fi speed test.
    let rows = [
        ("no MAC stored: the hash counts", meta(None, None), (0, 0, 1)),
        ("a real local MAC: the hash counts", meta(REAL, REAL), (0, 0, 1)),
        ("the placeholder of the host", meta(HIDDEN, None), (0, 1, 0)),
        ("the placeholder of a path", meta(REAL, HIDDEN), (0, 1, 0)),
    ];
    for (case, meta, want) in rows {
        let opts = Opts::for_session(Some(&meta));
        assert_eq!(shared_wan_run_of(opts, "wlo1", &["eth0"], own_wan, equal), want, "{case}");
    }
}

#[test]
fn lan_samples_summarize_and_annotate_outage_context() {
    use chrono::TimeZone;
    let day_t0 = Utc.with_ymd_and_hms(2026, 6, 15, 11, 0, 0).unwrap();
    let peak_t0 = Utc.with_ymd_and_hms(2026, 6, 15, 20, 0, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());

    for i in 0..4 {
        a.push(&env(
            day_t0 + Duration::minutes(i * 10),
            Record::Lan(LanSample { iface: "eth0".into(), prefix_len: Some(24), probed: 253, ping_alive: 2, arp_alive: 4, unique_seen: 5 }),
        ));
    }
    for i in 0..4 {
        a.push(&env(
            peak_t0 + Duration::minutes(i * 10),
            Record::Lan(LanSample {
                iface: "eth0".into(),
                prefix_len: Some(24),
                probed: 253,
                ping_alive: 6,
                arp_alive: if i == 1 { 18 } else { 12 },
                unique_seen: 21,
            }),
        ));
    }
    for s_idx in 0..10 {
        let t = peak_t0 + Duration::minutes(10) + Duration::seconds(s_idx);
        let bad = (3..=6).contains(&s_idx);
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, if bad { PathState::LanDown } else { PathState::Ok }, 3.0)));
    }

    let rep = a.finish(&[]);
    let lr = rep.lan.as_ref().expect("lan report present");
    assert_eq!(lr.samples, 8);
    assert_eq!(lr.arp_alive_max, Some(18));
    assert_eq!(lr.unique_seen_max, Some(21));
    assert_eq!(lr.offpeak_arp_alive_med, Some(4.0));
    assert_eq!(lr.peak_arp_alive_med, Some(12.0));
    assert!(rep.findings.iter().any(|f| f.contains("Active LAN devices")), "{:?}", rep.findings);
    assert!(rep.findings.iter().any(|f| f.contains("Evening client count increases")), "{:?}", rep.findings);
    assert!(rep.episodes.iter().any(|e| e.context.iter().any(|c| c.contains("LAN devices active: 18"))), "{:?}", rep.episodes);
    let md = to_markdown(&rep);
    assert!(md.contains("## LAN devices"), "{md}");
    assert!(md.contains("Evening (18–24) median 12 vs off-peak 4"), "{md}");
}

#[test]
fn fs_a10_roam_channel_change_overrun_and_suspend_attribution() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());

    for i in 0..90 {
        let t = t0 + Duration::seconds(i);
        // Outage 1 (15..25): roam + channel change nearby -> Wi-Fi context.
        let mut s_wifi = samp("wlo1", IfaceRole::Wifi, if (15..25).contains(&i) { PathState::LanDown } else { PathState::Ok }, 4.0);
        // Outage 2 (50..60): overrun on observer ticks -> Observer origin.
        if (50..60).contains(&i) {
            s_wifi = samp("wlo1", IfaceRole::Wifi, PathState::LanDown, 4.0);
            if let Record::Sample(ref mut inner) = s_wifi {
                inner.overrun = true;
            }
        }
        a.push(&env(t, s_wifi));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    a.push(&env(
        t0 + Duration::seconds(18),
        Record::Event(EventKind::Roam {
            iface: "wlo1".into(),
            from_bssid: Some("02:00:00:00:00:01".into()),
            to_bssid: Some("02:00:00:00:00:02".into()),
            not_before: None,
        }),
    ));
    a.push(&env(
        t0 + Duration::seconds(19),
        Record::Event(EventKind::ChannelChange { iface: "wlo1".into(), from_mhz: Some(5180), to_mhz: Some(5260), not_before: None }),
    ));

    // Outage 3 (110..120): SuspendGap covers the episode -> Observer origin.
    for i in 100..130 {
        let t = t0 + Duration::seconds(i);
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, if (110..120).contains(&i) { PathState::WanDown } else { PathState::Ok }, 4.0)));
    }
    a.push(&env(t0 + Duration::seconds(120), Record::Event(EventKind::SuspendGap { secs: 12.0 })));

    let rep = a.finish(&[]);
    assert!(rep.findings.iter().any(|f| f.contains("roamed between access points")), "{:?}", rep.findings);
    let ep_roam = rep.episodes.iter().find(|e| e.origin == IncidentOrigin::Network).expect("network episode present");
    assert!(ep_roam.context.iter().any(|c| c.contains("roamed")), "{:?}", ep_roam.context);
    assert!(ep_roam.context.iter().any(|c| c.contains("channel changed")), "{:?}", ep_roam.context);
    assert_eq!(rep.network_incidents, 1, "{:#?}", rep.episodes);
    assert_eq!(rep.observer_incidents, 2, "{:#?}", rep.episodes);
}

#[test]
fn host_own_traffic_excludes_stalls_and_short_drops() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..300 {
        let t = t0 + Duration::seconds(i);
        // 60..160: the host downloads at ~40 Mbit/s (5 MB/s); RTT rises, one short drop at 100..104.
        let load = (60..160).contains(&i);
        let bad = (100..104).contains(&i);
        let rtt = if load || i == 250 { 600.0 } else { 3.0 };
        let mut r = samp("wlo1", IfaceRole::Wifi, if bad { PathState::LanDown } else { PathState::Ok }, rtt);
        if let Record::Sample(s) = &mut r
            && load
            && !bad
        {
            s.rx_delta = Some(5_000_000);
        }
        a.push(&env(t, r));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    let r = a.finish(&[]);
    let w = r.ifaces.iter().find(|i| i.iface == "wlo1").unwrap();
    // Only the stall at 250 (no own traffic) counts.
    assert_eq!(w.stalls, 1, "{w:#?}");
    assert!(w.self_traffic_stalls >= 1, "{w:#?}");
    assert!((w.self_traffic_s - 96.0).abs() < 1.1, "{}", w.self_traffic_s);
    assert_eq!(r.observer_incidents, 1, "{r:#?}");
    assert_eq!(r.network_incidents, 0, "{r:#?}");
    assert!(r.observer_findings_msg.iter().any(|m| m.code == "o_self_traffic"), "{:?}", r.observer_findings);
}

#[test]
fn small_packet_storm_counts_as_host_traffic() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..200 {
        let t = t0 + Duration::seconds(i);
        // 50..120: ~3 Mbit/s but 5000 packets/s (torrent/DHT); RTT high, no loss.
        let storm = (50..120).contains(&i);
        let mut r = samp("wlo1", IfaceRole::Wifi, PathState::Ok, if storm { 600.0 } else { 3.0 });
        if let Record::Sample(s) = &mut r {
            s.pkt_delta = Some(if storm { 5000 } else { 12 });
            if storm {
                s.rx_delta = Some(375_000);
            }
        }
        a.push(&env(t, r));
    }
    let r = a.finish(&[]);
    let w = &r.ifaces[0];
    assert_eq!(w.stalls, 0, "{w:#?}");
    assert_eq!(w.self_traffic_stalls, 1, "{w:#?}");
    assert!((w.self_traffic_s - 70.0).abs() < 1.1, "{}", w.self_traffic_s);
}

/// A 10 s Wi-Fi outage (ticks 20..30) next to a good cable, with one host event at tick `at`.
fn wifi_outage_with_event(at: i64, ev: EventKind) -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..60 {
        let t = t0 + Duration::seconds(i);
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, if (20..30).contains(&i) { PathState::LanDown } else { PathState::Ok }, 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
    }
    a.push(&env(t0 + Duration::seconds(at), Record::Event(ev)));
    a.finish(&[])
}

#[test]
fn fs_a11_channel_change_before_the_outage_is_context_of_a_network_episode() {
    let ev = EventKind::ChannelChange { iface: "wlo1".into(), from_mhz: Some(5180), to_mhz: Some(5260), not_before: None };
    let r = wifi_outage_with_event(18, ev);
    assert_eq!(r.network_incidents, 1, "{r:#?}");
    assert!(r.episodes[0].context.iter().any(|c| c.contains("channel changed")), "{:?}", r.episodes[0].context);
}

#[test]
fn fs_b01_driver_reset_of_the_interface_makes_the_outage_an_observer_incident() {
    let ev = EventKind::host_alert(HostAlertKind::DriverReset, "ifindex 3 -> 7", Some("wlo1"));
    let r = wifi_outage_with_event(19, ev);
    assert_eq!(r.observer_incidents, 1, "{r:#?}");
    assert_eq!(r.network_incidents, 0, "{r:#?}");
}

#[test]
fn fs_b06_suspend_during_the_outage_makes_it_an_observer_incident() {
    let r = wifi_outage_with_event(25, EventKind::SuspendGap { secs: 12.0 });
    assert_eq!(r.observer_incidents, 1, "{r:#?}");
    assert_eq!(r.network_incidents, 0, "{r:#?}");
}

/// Task 0286, the roam row: the device roams at 11 s, Wi-Fi fails from 11 s to 14 s, and only the
/// station poll at 30 s sees the roam (the last poll was at 0 s). The poll event carries its window
/// (0 s to 30 s), and the roam explains the outage. Matched at the poll time alone (the rule
/// before), the roam was 16 s after the outage and was not near.
#[test]
fn a_roam_seen_only_by_the_poll_matches_by_its_window() {
    let has_roam = |not_before: Option<i64>| {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let mut a = Analyzer::new(Opts::default());
        for i in 0..60 {
            let t = t0 + Duration::seconds(i);
            if i == 30 {
                let nb = not_before.map(|s| t0 + Duration::seconds(s));
                a.push(&env(t, Record::Event(EventKind::Roam { iface: "wlo1".into(), from_bssid: None, to_bssid: None, not_before: nb })));
            }
            a.push(&env(t, samp("wlo1", IfaceRole::Wifi, if (11..14).contains(&i) { PathState::LanDown } else { PathState::Ok }, 3.0)));
            a.push(&env(t, samp("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0)));
        }
        let r = a.finish(&[]);
        assert_eq!(r.episodes.len(), 1, "{r:#?}");
        r.episodes[0].finding.evidence.iter().any(|e| e.msg.code == "a_roam")
    };
    assert!(has_roam(Some(0)), "the poll window 0..30 s touches the roam window of the outage");
    assert!(!has_roam(None), "control: the poll time alone (30 s) is outside the roam window");
}
