//! The state table of `TargetWatch` (design §5, brief hard cases). Placeholders only:
//! 192.0.2.0/24, 198.51.100.0/24, 02:00:00:00:00:0x, TestNet, OtherNet.

use super::*;
use crate::model::{IfaceRole, TargetStep};

const MAC_A: &str = "02:00:00:00:00:01";
const MAC_B: &str = "02:00:00:00:00:02";

fn target(iface: &str, role: IfaceRole, ssid: Option<&str>, mac: Option<&str>) -> PathTarget {
    PathTarget {
        iface: iface.into(),
        role,
        gateway_ip: "192.0.2.1".parse().ok(),
        gateway_mac: mac.map(Into::into),
        subnet: Some("192.0.2.0/24".into()),
        ssid: ssid.map(Into::into),
    }
}

/// Network A: the start target of both paths.
fn start_a() -> Vec<PathTarget> {
    vec![target("eth0", IfaceRole::Ethernet, None, Some(MAC_A)), target("wlo1", IfaceRole::Wifi, Some("TestNet"), Some(MAC_A))]
}

/// A gateway read; `mac` `None` with `ip` `None` is a path down.
fn gw(iface: &str, ip: &str, mac: Option<&str>, subnet: &str) -> Observation {
    let opt = |s: &str| (!s.is_empty()).then(|| s.to_string());
    Observation::Gateway { iface: iface.into(), ip: ip.parse().ok(), mac: mac.map(Into::into), subnet: opt(subnet) }
}

fn on_a(iface: &str) -> Observation {
    gw(iface, "192.0.2.1", Some(MAC_A), "192.0.2.0/24")
}

fn on_b(iface: &str) -> Observation {
    gw(iface, "198.51.100.1", Some(MAC_B), "198.51.100.0/24")
}

fn down(iface: &str) -> Observation {
    gw(iface, "", None, "")
}

fn ssid(iface: &str, s: &str) -> Observation {
    Observation::Ssid { iface: iface.into(), ssid: (!s.is_empty()).then(|| s.to_string()) }
}

fn change(iface: &str, step: TargetStep) -> NetworkChange {
    NetworkChange { iface: iface.into(), step }
}

/// The first observation that confirms a change: its index in the row and the change.
fn first_split(targets: Vec<PathTarget>, obs: Vec<Observation>) -> Option<(usize, NetworkChange)> {
    let mut w = TargetWatch::new(targets);
    let got: Vec<(usize, NetworkChange)> = obs.into_iter().enumerate().filter_map(|(i, o)| w.observe(o).map(|c| (i, c))).collect();
    assert!(got.len() <= 1, "a change is given once: {got:?}");
    got.into_iter().next()
}

/// One row: the case, the start targets, the observations, and the first split (index and change).
type Row = (&'static str, Vec<PathTarget>, Vec<Observation>, Option<(usize, NetworkChange)>);

#[test]
fn target_watch_state_table() {
    let at = |i: usize, c: NetworkChange| Some((i, c));
    let new_ip_same_subnet = gw("eth0", "192.0.2.1", Some(MAC_A), "192.0.2.0/24");
    let fill_mac_start = vec![target("eth0", IfaceRole::Ethernet, None, None)];
    #[rustfmt::skip]
    let rows: Vec<Row> = vec![
        ("one Different read: no split", start_a(), vec![on_b("eth0")], None),
        ("two Different reads in a row: split", start_a(), vec![on_b("eth0"), on_b("eth0")], at(1, change("eth0", TargetStep::GatewayMac))),
        ("an SSID change confirms with step ssid", start_a(), vec![ssid("wlo1", "OtherNet"), on_a("wlo1"), on_a("wlo1")], at(2, change("wlo1", TargetStep::Ssid))),
        ("Unknown between two Different reads neither counts nor resets", start_a(), vec![on_b("eth0"), down("eth0"), on_b("eth0")], at(2, change("eth0", TargetStep::GatewayMac))),
        ("Unknown reads alone never split", start_a(), vec![on_b("eth0"), down("eth0"), down("eth0"), down("eth0")], None),
        ("a Same read resets the count", start_a(), vec![on_b("eth0"), on_a("eth0"), on_b("eth0")], None),
        ("DHCP renew: new own IP in the same subnet", start_a(), vec![new_ip_same_subnet.clone(), new_ip_same_subnet.clone(), new_ip_same_subnet], None),
        ("Wi-Fi roam to a new BSSID: SSID and gateway MAC stay", start_a(), vec![ssid("wlo1", "TestNet"), on_a("wlo1"), on_a("wlo1"), on_a("wlo1")], None),
        ("Wi-Fi flaps A-B-A within 5 s: no read sees B", start_a(), vec![ssid("wlo1", "OtherNet"), ssid("wlo1", "TestNet"), on_a("wlo1"), ssid("wlo1", "OtherNet"), ssid("wlo1", "TestNet"), on_a("wlo1")], None),
        // Real rates (review r2 f1): the station poll runs every 10 s or more, the gateway read every 5 s.
        ("flap A-B-A at real rates: the poll sees B, the next two reads are on A again", start_a(), vec![ssid("wlo1", "TestNet"), on_a("wlo1"), ssid("wlo1", "OtherNet"), on_a("wlo1"), on_a("wlo1"), ssid("wlo1", "TestNet"), on_a("wlo1")], None),
        ("failed SSID read between two good reads: no split", start_a(), vec![ssid("wlo1", "OtherNet"), on_a("wlo1"), on_a("wlo1"), on_a("wlo1")], None),
        ("path down for 1 min, then back on A", start_a(), [vec![down("wlo1"), ssid("wlo1", "")], vec![down("wlo1"); 12], vec![ssid("wlo1", "TestNet"), on_a("wlo1"), on_a("wlo1")]].concat(), None),
        ("Ethernet stays, Wi-Fi joins B (owner Q1: split all)", start_a(), vec![on_a("eth0"), ssid("wlo1", "OtherNet"), on_b("wlo1"), on_a("eth0"), on_b("wlo1")], at(4, change("wlo1", TargetStep::Ssid))),
        ("return to A after a split to B (owner Q3): the B session splits", vec![target("wlo1", IfaceRole::Wifi, Some("OtherNet"), Some(MAC_B))], vec![ssid("wlo1", "TestNet"), on_a("wlo1"), on_a("wlo1")], at(2, change("wlo1", TargetStep::Ssid))),
        ("a fill of the MAC is no change", fill_mac_start.clone(), vec![on_a("eth0"), on_a("eth0"), on_a("eth0")], None),
        ("after a fill a new MAC splits (T13)", fill_mac_start, vec![on_a("eth0"), gw("eth0", "192.0.2.1", Some(MAC_B), "192.0.2.0/24"), gw("eth0", "192.0.2.1", Some(MAC_B), "192.0.2.0/24")], at(2, change("eth0", TargetStep::GatewayMac))),
        ("a path not in the targets is not compared", start_a(), vec![on_b("wlan9"), on_b("wlan9")], None),
        ("after the split no second change", start_a(), vec![on_b("eth0"), on_b("eth0"), on_b("eth0"), on_b("wlo1"), on_b("wlo1")], at(1, change("eth0", TargetStep::GatewayMac))),
    ];
    for (case, targets, obs, want) in rows {
        assert_eq!(first_split(targets, obs), want, "{case}");
    }
}
