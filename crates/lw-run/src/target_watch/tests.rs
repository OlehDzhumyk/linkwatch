//! The state table of `TargetWatch` (design §5, brief hard cases). Placeholders only:
//! 192.0.2.0/24, 198.51.100.0/24, 02:00:00:00:00:0x, TestNet, OtherNet.

use super::*;
use crate::model::{IfaceRole, TargetStep};

const MAC_A: &str = "02:00:00:00:00:01";
const MAC_B: &str = "02:00:00:00:00:02";
/// The constant that macOS gives in place of the router MAC (task 0648).
const HIDDEN: &str = "02:00:00:00:00:00";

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

/// One 5 s read: the gateway fields and the SSID at the same moment. An empty text is no value (a
/// path down, or a read that failed). `wlo1` is the Wi-Fi path; any other name is Ethernet.
fn read(iface: &str, ssid: &str, ip: &str, mac: Option<&str>, subnet: &str) -> Observation {
    let opt = |s: &str| (!s.is_empty()).then(|| s.to_string());
    let role = if iface == "wlo1" { IfaceRole::Wifi } else { IfaceRole::Ethernet };
    PathTarget {
        iface: iface.into(),
        role,
        gateway_ip: ip.parse().ok(),
        gateway_mac: mac.map(Into::into),
        subnet: opt(subnet),
        ssid: opt(ssid),
    }
}

fn gw(iface: &str, ip: &str, mac: Option<&str>, subnet: &str) -> Observation {
    read(iface, "", ip, mac, subnet)
}

/// A read of network A; on `wlo1` with SSID `ssid` ("" is a failed SSID read).
fn a_with_ssid(iface: &str, ssid: &str) -> Observation {
    read(iface, ssid, "192.0.2.1", Some(MAC_A), "192.0.2.0/24")
}

fn on_a(iface: &str) -> Observation {
    a_with_ssid(iface, if iface == "wlo1" { "TestNet" } else { "" })
}

fn on_b(iface: &str) -> Observation {
    read(iface, if iface == "wlo1" { "OtherNet" } else { "" }, "198.51.100.1", Some(MAC_B), "198.51.100.0/24")
}

fn down(iface: &str) -> Observation {
    gw(iface, "", None, "")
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
    let fill_mac_start = vec![target("eth0", IfaceRole::Ethernet, None, None)];
    let mac_b_same_ip = gw("eth0", "192.0.2.1", Some(MAC_B), "192.0.2.0/24");
    let hidden = gw("eth0", "192.0.2.1", Some(HIDDEN), "192.0.2.0/24");
    let other_ssid = a_with_ssid("wlo1", "OtherNet");
    #[rustfmt::skip]
    let rows: Vec<Row> = vec![
        ("one Different read: no split", start_a(), vec![on_b("eth0")], None),
        ("two Different reads in a row: split", start_a(), vec![on_b("eth0"), on_b("eth0")], at(1, change("eth0", TargetStep::GatewayMac))),
        ("an SSID change confirms with step ssid", start_a(), vec![other_ssid.clone(), other_ssid.clone()], at(1, change("wlo1", TargetStep::Ssid))),
        ("Unknown between two Different reads neither counts nor resets", start_a(), vec![on_b("eth0"), down("eth0"), on_b("eth0")], at(2, change("eth0", TargetStep::GatewayMac))),
        ("Unknown reads alone never split", start_a(), vec![on_b("eth0"), down("eth0"), down("eth0"), down("eth0")], None),
        ("a Same read resets the count", start_a(), vec![on_b("eth0"), on_a("eth0"), on_b("eth0")], None),
        ("Wi-Fi roam to a new BSSID (not read): SSID and gateway MAC stay", start_a(), vec![on_a("wlo1"), on_a("wlo1"), on_a("wlo1")], None),
        // Each 5 s read carries the SSID of that moment (review r2 f1): a flap that one read sees counts once.
        ("flap A-B-A at real rates: the poll sees B, the next two reads are on A again", start_a(), vec![on_a("wlo1"), other_ssid.clone(), on_a("wlo1"), on_a("wlo1")], None),
        ("failed SSID read between two good reads: no split", start_a(), vec![on_a("wlo1"), other_ssid.clone(), a_with_ssid("wlo1", ""), on_a("wlo1"), on_a("wlo1")], None),
        ("a failed SSID read is Unknown for its step: the gateway MAC decides", start_a(), vec![a_with_ssid("wlo1", ""), a_with_ssid("wlo1", ""), a_with_ssid("wlo1", "")], None),
        ("path down for 1 min, then back on A", start_a(), [vec![down("wlo1"); 13], vec![on_a("wlo1"), on_a("wlo1")]].concat(), None),
        ("Ethernet stays, Wi-Fi joins B (owner Q1: split all)", start_a(), vec![on_a("eth0"), on_b("wlo1"), on_a("eth0"), on_b("wlo1")], at(3, change("wlo1", TargetStep::Ssid))),
        ("return to A after a split to B (owner Q3): the B session splits", vec![target("wlo1", IfaceRole::Wifi, Some("OtherNet"), Some(MAC_B))], vec![on_a("wlo1"), on_a("wlo1")], at(1, change("wlo1", TargetStep::Ssid))),
        ("a fill of the MAC is no change", fill_mac_start.clone(), vec![on_a("eth0"), on_a("eth0"), on_a("eth0")], None),
        ("after a fill a new MAC splits (T13)", fill_mac_start, vec![on_a("eth0"), mac_b_same_ip.clone(), mac_b_same_ip.clone()], at(2, change("eth0", TargetStep::GatewayMac))),
        ("a path not in the targets: its first read is its target, so the same network gives no change", start_a(), vec![on_b("wlan9"), on_b("wlan9")], None),
        // Task 0457: a path added during the run is watched from its first read on (that read is its target).
        ("a hot-added path: its first read is its target, another network splits", start_a(), vec![on_a("eth1"), on_b("eth1"), on_b("eth1")], at(2, change("eth1", TargetStep::GatewayMac))),
        ("a hot-added path first down: a later read fills it, another network splits", start_a(), vec![down("eth1"), on_a("eth1"), on_b("eth1"), on_b("eth1")], at(3, change("eth1", TargetStep::GatewayMac))),
        ("two paths added in one rescan are watched each", start_a(), vec![on_a("eth1"), on_a("eth2"), on_b("eth2"), on_b("eth2")], at(3, change("eth2", TargetStep::GatewayMac))),
        // Task 0648: the location permission comes or goes during the run.
        ("the placeholder, then the real MAC", vec![target("eth0", IfaceRole::Ethernet, None, Some(HIDDEN))], vec![hidden.clone(), on_a("eth0"), on_a("eth0")], None),
        ("the first real MAC is the target: another one splits", vec![target("eth0", IfaceRole::Ethernet, None, Some(HIDDEN))], vec![on_a("eth0"), mac_b_same_ip.clone(), mac_b_same_ip.clone()], at(2, change("eth0", TargetStep::GatewayMac))),
        ("the real MAC, then the placeholder", start_a(), vec![on_a("eth0"), hidden.clone(), hidden.clone(), hidden.clone(), on_a("eth0")], None),
        ("after the split no second change", start_a(), vec![on_b("eth0"), on_b("eth0"), on_b("eth0"), on_b("wlo1"), on_b("wlo1")], at(1, change("eth0", TargetStep::GatewayMac))),
    ];
    for (case, targets, obs, want) in rows {
        assert_eq!(first_split(targets, obs), want, "{case}");
    }
}

/// Two paths fill in the same second: one list has both fills. No new field, no list.
#[test]
fn the_fills_of_two_paths_are_given_together_and_once() {
    let empty = |iface: &str, role| PathTarget { iface: iface.into(), role, gateway_ip: None, gateway_mac: None, subnet: None, ssid: None };
    let mut w = TargetWatch::new(vec![empty("eth0", IfaceRole::Ethernet), empty("wlo1", IfaceRole::Wifi)]);
    assert_eq!(w.observe(on_a("eth0")), None);
    assert_eq!(w.observe(on_a("wlo1")), None);
    assert_eq!(w.take_filled(), Some(start_a()));
    assert_eq!(w.take_filled(), None);
    assert_eq!(w.observe(on_a("eth0")), None);
    assert_eq!(w.take_filled(), None, "a read with nothing new");
    assert_eq!(w.observe(on_b("eth0")), None);
    assert_eq!(w.take_filled(), None, "another network never fills a target");
}

/// Task 0457: a path added during the run reaches `meta.json` with its first read, also a read of a
/// path down (the path is listed; its fields fill later).
#[test]
fn a_hot_added_path_is_given_to_meta_with_its_first_read() {
    let mut w = TargetWatch::new(start_a());
    assert_eq!(w.observe(down("eth1")), None);
    let mut want = start_a();
    want.push(down("eth1"));
    assert_eq!(w.take_filled(), Some(want));
    assert_eq!(w.observe(on_a("eth1")), None);
    assert_eq!(w.take_filled().map(|t| t[2].clone()), Some(on_a("eth1")));
    assert_eq!(w.observe(down("eth1")), None);
    assert_eq!(w.take_filled(), None, "a second read of a known path with nothing new");
}

/// Task 0498 (review r1 f1, f3): the gateway/DHCP check runs on the LAN of the session target only.
#[test]
fn the_dhcp_check_runs_on_the_lan_of_the_session_target_only() {
    const MAC_C: &str = "02:00:00:00:00:03";
    // A path with no gateway at all: no IP and no MAC, only a subnet (f3).
    let no_gw = PathTarget { gateway_ip: None, gateway_mac: None, ..target("eth1", IfaceRole::Ethernet, None, None) };
    let hidden = PathTarget { gateway_mac: Some(HIDDEN.into()), ..no_gw.clone() };
    let no_gw_other_lan = PathTarget { subnet: Some("198.51.100.0/24".into()), ..no_gw.clone() };
    // A Wi-Fi path whose SSID is never read (review 0498 r2 f2): the subnet rule alone.
    let no_ssid = target("wlan1", IfaceRole::Wifi, None, Some(MAC_A));
    let rogue_no_ssid = PathTarget { gateway_ip: "192.0.2.99".parse().ok(), gateway_mac: Some(MAC_C.into()), ..no_ssid.clone() };
    let mut targets = start_a();
    targets.extend([no_gw.clone(), no_ssid.clone()]);
    let w = TargetWatch::new(targets);
    let rows: [(&str, Observation, bool); 14] = [
        ("same network", on_a("eth0"), true),
        ("rogue gateway on the same subnet (f1)", gw("eth0", "192.0.2.99", Some(MAC_C), "192.0.2.0/24"), true),
        ("rogue gateway on the same subnet and SSID", read("wlo1", "TestNet", "192.0.2.99", Some(MAC_C), "192.0.2.0/24"), true),
        ("same subnet, SSID not read", read("wlo1", "", "192.0.2.99", Some(MAC_C), "192.0.2.0/24"), false),
        ("same subnet, another SSID", read("wlo1", "OtherNet", "192.0.2.1", Some(MAC_A), "192.0.2.0/24"), false),
        ("another network", on_b("eth0"), false),
        ("path down", down("eth0"), false),
        ("no gateway on the target and on the read (f3)", no_gw, true),
        ("no gateway, and the placeholder as its MAC (0648)", hidden, true),
        ("no gateway on both sides, another subnet (r2 f1)", no_gw_other_lan, false),
        ("Wi-Fi with no SSID: rogue gateway on the same subnet (r2 f2)", rogue_no_ssid.clone(), true),
        ("Wi-Fi with no SSID: another subnet", PathTarget { subnet: Some("198.51.100.0/24".into()), ..rogue_no_ssid }, false),
        ("no gateway on the target, a gateway on the read", gw("eth1", "192.0.2.1", Some(MAC_A), "192.0.2.0/24"), false),
        ("a path not in the targets yet", on_a("eth9"), false),
    ];
    for (case, obs, want) in rows {
        assert_eq!(w.on_session_lan(&obs), want, "{case}");
    }
}
