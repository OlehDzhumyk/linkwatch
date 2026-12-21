//! Tests of the advisor (`advice.rs`).

use super::*;
use crate::PortCheck;
use lw_live::IfaceLive;
use lw_model::*;

#[test]
fn flags_classic_wifi_and_port_misconfigurations() {
    let mut snap = LiveSnapshot::default();
    snap.ifaces.insert(
        "wlo1".into(),
        IfaceLive {
            name: "wlo1".into(),
            role: Some(IfaceRole::Wifi),
            wifi: Some(WifiStation {
                iface: "wlo1".into(),
                connected: true,
                bssid: Some("00:00:5e:00:53:01".into()),
                freq_mhz: Some(2422),
                channel: Some(3),
                width_mhz: Some(40),
                signal_avg_dbm: Some(-79),
                power_save: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    snap.last_scan.insert(
        "wlo1".into(),
        ScanReport {
            iface: "wlo1".into(),
            fresh: true,
            reason: None,
            bss: vec![ScanBss {
                bssid: "00:00:5e:00:53:01".into(),
                freq_mhz: 2422,
                channel: Some(3),
                security: Some("WEP".into()),
                wps: true,
                associated: true,
                ..Default::default()
            }],
        },
    );
    let audit = RouterAudit {
        gateway_ip: Some("192.0.2.1".into()),
        ports: vec![PortCheck { port: 23, service: "Telnet".into(), open: true, risk: "high".into() }],
        ..Default::default()
    };

    let res = evaluate(&snap, Some(&audit));
    let ids: Vec<&str> = res.items.iter().map(|i| i.id.as_str()).collect();
    let want =
        ["wifi_weak_wlo1", "wifi_ps_wlo1", "wifi_24_overlap_wlo1", "wifi_24_40mhz_wlo1", "wifi_sec_wlo1", "wifi_wps_wlo1", "port_high_23"];
    for id in want {
        assert!(ids.contains(&id), "no {id} in {ids:?}");
    }
}

#[test]
fn failing_verdict_is_never_reported_as_clean() {
    for v in [Verdict::WifiProblem, Verdict::UpstreamProblem] {
        let res = evaluate(&LiveSnapshot { verdict: Some(LiveVerdict::new(v, false)), ..Default::default() }, None);
        assert_eq!(res.items[0].code, format!("verdict_{}", v.as_str()));
        assert_eq!(res.items[0].severity, "critical");
        assert!(res.items.iter().all(|i| i.code != "all_clean"));
    }
}

/// Task 0317 (ADR 0010): the advice reads "one path" from the monitor (`LiveVerdict::one_path`),
/// as the alert does, not from a count of its own over the interfaces.
#[test]
fn a_layer_of_one_path_says_the_router_is_not_excluded() {
    use PathState::{IspDown, LinkDown};
    use Verdict::{Dns, LineProblem as Line, WifiProblem as Wifi};
    let path = |name: &str, role, s| (name.to_string(), IfaceLive { role: Some(role), state: Some(s), ..Default::default() });
    let rows = [
        // Ethernet alone; the Wi-Fi adapter never associated (the monitor leaves it out).
        (Line, vec![path("eth0", IfaceRole::Ethernet, IspDown), path("wlo1", IfaceRole::Wifi, LinkDown)], true, true),
        // Wi-Fi alone; the cable measured earlier is unplugged.
        (Dns, vec![path("wlo1", IfaceRole::Wifi, IspDown), path("eth0", IfaceRole::Ethernet, LinkDown)], true, true),
        // Both paths take part.
        (Line, vec![path("wlo1", IfaceRole::Wifi, IspDown), path("eth0", IfaceRole::Ethernet, IspDown)], false, false),
        // The snapshot lists one path, but the monitor says that two take part.
        (Line, vec![path("wlo1", IfaceRole::Wifi, IspDown)], false, false),
        // One path cannot prove a Wi-Fi fault, so it has no caveat.
        (Wifi, vec![path("wlo1", IfaceRole::Wifi, IspDown)], true, false),
    ];
    for (v, ifaces, one_path, want) in rows {
        let snap =
            LiveSnapshot { verdict: Some(LiveVerdict::new(v, one_path)), ifaces: ifaces.into_iter().collect(), ..Default::default() };
        let res = evaluate(&snap, None);
        assert_eq!(res.items.iter().any(|i| i.code == "verdict_one_path"), want, "{v:?}, one path {one_path}");
    }
}

/// Task 0364: a failing live verdict with the stall mark gets the stall item in place of the item
/// of its layer; the one-path item stays (another fact). `AllOk` with the mark has no stall item.
#[test]
fn a_failing_live_verdict_with_the_stall_mark_names_the_host() {
    let stalled = |v, one_path| LiveSnapshot {
        verdict: Some(LiveVerdict { host_stalled: true, ..LiveVerdict::new(v, one_path) }),
        ..Default::default()
    };
    for v in [Verdict::RouterProblem, Verdict::SinglePath, Verdict::UpstreamProblem] {
        let codes: Vec<String> = evaluate(&stalled(v, false), None).items.into_iter().map(|i| i.code).collect();
        assert!(codes.contains(&"verdict_host_stalled".to_string()), "{v:?}: {codes:?}");
        assert!(!codes.contains(&format!("verdict_{}", v.as_str())), "{v:?}: {codes:?}");
    }
    let codes: Vec<String> = evaluate(&stalled(Verdict::UpstreamProblem, true), None).items.into_iter().map(|i| i.code).collect();
    assert!(codes.contains(&"verdict_one_path".to_string()), "{codes:?}");
    let codes: Vec<String> = evaluate(&stalled(Verdict::AllOk, false), None).items.into_iter().map(|i| i.code).collect();
    assert_eq!(codes, ["all_clean"]);
}

#[test]
fn clean_snapshot_reports_ok_summary() {
    let res = evaluate(&LiveSnapshot::default(), None);
    assert_eq!(res.items.len(), 1);
    assert_eq!(res.items[0].severity, "ok");
}

/// Task 0293: the advisor uses the weak-signal limit of the core (`<=`), so at exactly -75 dBm
/// it gives the weak-signal item, as the headline and the support pack say "weak". Task 0346:
/// the item names the limit of `lw_model::limits`, with a typographic minus.
#[test]
fn weak_signal_item_starts_at_the_core_limit() {
    for (dbm, want) in [(-76, true), (-75, true), (-74, false)] {
        let mut snap = LiveSnapshot::default();
        let wifi = WifiStation { iface: "wlo1".into(), connected: true, signal_avg_dbm: Some(dbm), ..Default::default() };
        snap.ifaces.insert("wlo1".into(), IfaceLive { name: "wlo1".into(), wifi: Some(wifi), ..Default::default() });
        let res = evaluate(&snap, None);
        let item = res.items.iter().find(|i| i.code == "wifi_weak");
        assert_eq!(item.is_some(), want, "{dbm} dBm");
        if let Some(i) = item {
            let limit = format!("the −{} dBm weak limit", -lw_model::limits::WEAK_SIGNAL_DBM);
            assert!(i.evidence.contains(&limit), "{}", i.evidence);
        }
    }
}
