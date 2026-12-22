//! The state table of `same_target` (docs/design/target-network.md §3): one row per case that the
//! rule alone decides. Placeholders only: 192.0.2.0/24, 2001:db8::/64, 02:00:00:00:00:0x, TestNet.

use super::*;
use crate::model::{IfaceRole, PathTarget, SessionMeta, TargetMatch, TargetStep};
use std::net::IpAddr;

const MAC_A: &str = "02:00:00:00:00:01";
const MAC_B: &str = "02:00:00:00:00:02";
/// The constant that macOS gives in place of the router MAC (task 0648).
const HIDDEN: &str = "02:00:00:00:00:00";
const GW: &str = "192.0.2.1";
const NET: &str = "192.0.2.0/24";

fn ip(s: &str) -> Option<IpAddr> {
    s.parse().ok()
}

/// A Wi-Fi target; an empty text is an unknown field.
fn wifi(ssid: &str, mac: &str, gw: &str, net: &str) -> PathTarget {
    let opt = |s: &str| (!s.is_empty()).then(|| s.to_string());
    PathTarget { iface: "wlo1".into(), role: IfaceRole::Wifi, gateway_ip: ip(gw), gateway_mac: opt(mac), subnet: opt(net), ssid: opt(ssid) }
}

fn eth(mac: &str, gw: &str, net: &str) -> PathTarget {
    PathTarget { iface: "eth0".into(), role: IfaceRole::Ethernet, ssid: None, ..wifi("", mac, gw, net) }
}

/// An Ethernet target that carries an SSID (a reader bug or an old file): the SSID must not decide.
fn eth_ssid(ssid: &str) -> PathTarget {
    PathTarget { ssid: Some(ssid.into()), ..eth(MAC_A, GW, NET) }
}

use TargetMatch::{Different, Same, Unknown};
use TargetStep::{GatewayIpSubnet, GatewayMac, Ssid};

#[test]
fn same_target_state_table() {
    let home = wifi("TestNet", MAC_A, GW, NET);
    #[rustfmt::skip]
    let rows: Vec<(&str, PathTarget, PathTarget, TargetMatch)> = vec![
        ("T1 DHCP renewal: new own address in the same subnet, same MAC", home.clone(), home.clone(), Same(GatewayMac)),
        ("T2 the same router gives another subnet", home.clone(), wifi("TestNet", MAC_A, "198.51.100.1", "198.51.100.0/24"), Same(GatewayMac)),
        ("T3 roaming (BSSID is not in the target): SSID and MAC equal", home.clone(), home.clone(), Same(GatewayMac)),
        ("T4 mesh node: the gateway MAC is the router's", home.clone(), wifi("TestNet", MAC_A, GW, NET), Same(GatewayMac)),
        ("T5 router replaced, same SSID and subnet (owner Q2)", home.clone(), wifi("TestNet", MAC_B, GW, NET), Different(GatewayMac)),
        ("T6 device moved: another SSID", home.clone(), wifi("OtherNet", MAC_B, "198.51.100.1", "198.51.100.0/24"), Different(Ssid)),
        ("T6 device moved, Ethernet: another MAC", eth(MAC_A, GW, NET), eth(MAC_B, "198.51.100.1", "198.51.100.0/24"), Different(GatewayMac)),
        ("T7 Wi-Fi joins another known network", home.clone(), wifi("OtherNet", MAC_B, GW, NET), Different(Ssid)),
        ("T8 guest SSID of the same router", home.clone(), wifi("TestNet-guest", MAC_A, GW, NET), Different(Ssid)),
        ("T9 Wi-Fi path changes network while Ethernet stays", home.clone(), wifi("OtherNet", MAC_A, GW, NET), Different(Ssid)),
        ("T9 the Ethernet path of the same host stays", eth(MAC_A, GW, NET), eth(MAC_A, GW, NET), Same(GatewayMac)),
        ("T10 VPN up: the per-path gateway does not change", home.clone(), home.clone(), Same(GatewayMac)),
        ("T11 Wi-Fi joins later: nothing known at start", wifi("", "", "", ""), home.clone(), Unknown),
        ("T11 MAC unknown at start, SSID only", wifi("TestNet", "", "", ""), home.clone(), Unknown),
        ("T12 MAC unknown on both sides, IP and subnet equal", wifi("", "", GW, NET), wifi("", "", GW, NET), Same(GatewayIpSubnet)),
        ("T13 another router behind the same IP, MAC unknown at start", wifi("", "", GW, NET), wifi("", MAC_B, GW, NET), Same(GatewayIpSubnet)),
        ("T14 path down: no fields now", home.clone(), wifi("", "", "", ""), Unknown),
        ("T15 hidden SSID (empty): MAC decides", wifi("", MAC_A, GW, NET), home.clone(), Same(GatewayMac)),
        ("T15 hidden SSID, other router", wifi("", MAC_B, GW, NET), home.clone(), Different(GatewayMac)),
        ("T16 back on network A after a split to B", wifi("OtherNet", MAC_B, GW, NET), home.clone(), Different(Ssid)),
        ("(a) same SSID, different gateway MAC", home.clone(), wifi("TestNet", MAC_B, GW, NET), Different(GatewayMac)),
        ("(b) same SSID and MAC, new BSSID", home.clone(), home.clone(), Same(GatewayMac)),
        ("(c) SSID differs, all else equal", home.clone(), wifi("OtherNet", MAC_A, GW, NET), Different(Ssid)),
        ("(d) MAC unknown on one side, IP and subnet equal", wifi("TestNet", "", GW, NET), home.clone(), Same(GatewayIpSubnet)),
        ("(d) all unknown", wifi("", "", "", ""), wifi("", "", "", ""), Unknown),
        ("IP equal, subnet differs, no MAC", wifi("", "", GW, NET), wifi("", "", GW, "192.0.2.0/25"), Different(GatewayIpSubnet)),
        ("IP equal, subnet unknown on one side, no MAC", wifi("", "", GW, NET), wifi("", "", GW, ""), Unknown),
        ("Ethernet without SSID: MAC decides", eth(MAC_A, GW, NET), eth(MAC_A, "198.51.100.1", NET), Same(GatewayMac)),
        ("IPv6-only gateway, MAC unknown", eth("", "2001:db8::1", "2001:db8::/64"), eth("", "2001:db8::1", "2001:db8::/64"), Same(GatewayIpSubnet)),
        ("IPv6-only gateway, another gateway", eth("", "2001:db8::1", "2001:db8::/64"), eth("", "2001:db8::2", "2001:db8::/64"), Different(GatewayIpSubnet)),
        ("DHCP renewal: new own IP, same subnet and MAC", eth(MAC_A, GW, NET), eth(MAC_A, GW, NET), Same(GatewayMac)),
        ("MAC case differs only", eth(MAC_A, GW, NET), eth(&MAC_A.to_uppercase(), GW, NET), Same(GatewayMac)),
        ("an all-zero MAC (incomplete ARP entry) is unknown", eth("00:00:00:00:00:00", GW, NET), eth(MAC_B, GW, NET), Same(GatewayIpSubnet)),
        ("f1 IPv4 gateway at start, IPv6-only gateway now, no MAC", eth("", GW, NET), eth("", "2001:db8::1", "2001:db8::/64"), Unknown),
        ("f1 the same family again decides", eth("", GW, NET), eth("", "198.51.100.1", "198.51.100.0/24"), Different(GatewayIpSubnet)),
        ("f2 a broadcast MAC is unknown", eth("ff:ff:ff:ff:ff:ff", GW, NET), eth(MAC_B, GW, NET), Same(GatewayIpSubnet)),
        ("0648 the placeholder of macOS is unknown", eth(HIDDEN, GW, NET), eth(MAC_B, GW, NET), Same(GatewayIpSubnet)),
        ("0648 the placeholder on both sides is not one router", eth(HIDDEN, GW, ""), eth(HIDDEN, "198.51.100.1", ""), Unknown),
        ("0648 a multicast MAC is unknown", eth("01:00:5e:00:00:01", GW, ""), eth(MAC_B, GW, ""), Unknown),
        ("0648 a real local MAC decides", eth("02:11:22:33:44:55", GW, NET), eth(MAC_B, GW, NET), Different(GatewayMac)),
        ("f2 placeholder text is unknown", eth("<incomplete>", GW, NET), eth(MAC_B, GW, NET), Same(GatewayIpSubnet)),
        ("f2 five octets are unknown", eth("02:00:00:00:00", GW, NET), eth(MAC_B, GW, NET), Same(GatewayIpSubnet)),
        ("r2 f4 a leading + is not an octet", eth("+2:00:00:00:00:01", GW, NET), eth(MAC_B, GW, NET), Same(GatewayIpSubnet)),
        ("f2 the octets decide, not the separator", eth("02-00-00-00-00-01", GW, NET), eth(MAC_A, GW, NET), Same(GatewayMac)),
        ("f3 an SSID on an Ethernet path is not read", eth_ssid("TestNet"), eth_ssid("OtherNet"), Same(GatewayMac)),
        ("f4 a host address in the subnet field is the same subnet", eth("", GW, "192.0.2.5/24"), eth("", GW, NET), Same(GatewayIpSubnet)),
        ("f4 IPv6 text case and zeros", eth("", "2001:db8::1", "2001:DB8:0::/64"), eth("", "2001:db8::1", "2001:db8::/64"), Same(GatewayIpSubnet)),
        ("f4 a subnet that does not parse is unknown", eth("", GW, "not a subnet"), eth("", GW, NET), Unknown),
    ];
    for (case, a, b, want) in rows {
        assert_eq!(same_target(&a, &b), want, "{case}");
        assert_eq!(same_target(&b, &a), want, "{case} (sides swapped)");
    }
}

/// A missing field never splits: the same network with any fields dropped on either side is never
/// `Different`.
#[test]
fn a_missing_field_never_gives_different() {
    let full = wifi("TestNet", MAC_A, GW, NET);
    let drop = |mask: u8| PathTarget {
        ssid: full.ssid.clone().filter(|_| mask & 1 == 0),
        gateway_mac: full.gateway_mac.clone().filter(|_| mask & 2 == 0),
        gateway_ip: full.gateway_ip.filter(|_| mask & 4 == 0),
        subnet: full.subnet.clone().filter(|_| mask & 8 == 0),
        ..full.clone()
    };
    for (ma, mb) in (0..16u8).flat_map(|a| (0..16u8).map(move |b| (a, b))) {
        let got = same_target(&drop(ma), &drop(mb));
        assert!(!matches!(got, Different(_)), "masks {ma:#06b} / {mb:#06b}: {got:?}");
    }
}

/// (e) A `meta.json` written before task 0442 has no `targets`: it loads, and no path differs, so
/// the start rule continues the session as before.
#[test]
fn an_old_meta_has_no_targets_and_no_path_differs() {
    let old = r#"{"v":1,"session":"s1","started":"2026-12-01T00:00:00Z","host":"h","version":"0.13.0","config":{}}"#;
    let meta: SessionMeta = serde_json::from_str(old).unwrap_or_else(|e| panic!("an old meta.json must load: {e}"));
    assert!(meta.targets.is_empty());
    let now = [wifi("OtherNet", MAC_B, GW, NET), eth(MAC_B, GW, NET)];
    assert_eq!(first_difference(&meta.targets, &now), None);
}

#[test]
fn first_difference_names_the_path_and_the_step() {
    let stored = [eth(MAC_A, GW, NET), wifi("TestNet", MAC_A, GW, NET)];
    assert_eq!(first_difference(&stored, &[eth(MAC_A, GW, NET), wifi("TestNet", MAC_A, GW, NET)]), None);
    assert_eq!(first_difference(&stored, &[eth(MAC_A, GW, NET), wifi("OtherNet", MAC_A, GW, NET)]), Some(("wlo1", Ssid)));
    // A path that only one side has is not compared (a path down, or a path added to the config).
    assert_eq!(first_difference(&stored, &[wifi("TestNet", "", "", "")]), None);
    assert_eq!(first_difference(&stored[..1], &[wifi("OtherNet", MAC_B, GW, NET)]), None);
}

/// A fill takes only known values and never overwrites a known one (design §3, D4).
#[test]
fn a_fill_takes_only_unknown_fields() {
    let mut t = wifi("TestNet", "00:00:00:00:00:00", "", "");
    assert!(fill(&mut t, &wifi("OtherNet", MAC_B, GW, NET)));
    assert_eq!(t, wifi("TestNet", MAC_B, GW, NET));
    assert!(!fill(&mut t, &wifi("", MAC_A, "198.51.100.1", "")));
    assert_eq!(t, wifi("TestNet", MAC_B, GW, NET));
}

/// Task 0648: the placeholder is no value. The first real MAC fills it, and it fills nothing.
#[test]
fn the_placeholder_is_filled_and_fills_nothing() {
    let mut t = eth(HIDDEN, GW, NET);
    assert!(fill(&mut t, &eth(MAC_A, GW, NET)));
    assert_eq!(t, eth(MAC_A, GW, NET));
    assert!(!fill(&mut t, &eth(HIDDEN, GW, NET)));
    assert_eq!(t, eth(MAC_A, GW, NET));
    let mut unknown = eth("", GW, NET);
    assert!(!fill(&mut unknown, &eth(HIDDEN, GW, NET)));
    assert_eq!(unknown, eth("", GW, NET));
}
