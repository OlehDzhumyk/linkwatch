//! "Full access for everyone": each of E1-E5 false alone, and the state table D1-D15 of §6 with one
//! row for each local address.

use super::*;

/// Asks for a request from `peer` to `local`; the route back leaves by `route` without a gateway.
fn everyone(h: &Host, peer: &str, local: &str, route: &str) -> bool {
    let req = HomeRequest { host: false, peer: peer.parse().unwrap(), local: local.parse().ok() };
    h.view().everyone(&req, Some(OWNER), Some(RouteBack { iface: route, via_gateway: false }))
}

/// One fact is wrong in each row, all others are the ones of D1. The request goes to the cable address.
#[test]
fn each_condition_alone_says_no() {
    assert!(everyone(&d1(), DEVICE, CABLE, "eth0"), "nothing is wrong");
    type Change = fn(&mut Host);
    let rows: &[(&str, Change)] = &[
        ("E1 the choice is off", |h| h.record.as_mut().unwrap().everyone_for = None),
        ("E1 the choice of another owner token", |h| h.record.as_mut().unwrap().everyone_for = Some("fedcba9876543210".into())),
        ("E1 home mode is off", |h| h.record.as_mut().unwrap().enabled = false),
        ("E1 no record", |h| h.record = None),
        ("E2 the path is away", |h| h.path("eth0").gateway_mac = Some(OTHER_ROUTER.into())),
        ("E2 own addresses not known", |h| h.facts.own_addrs = None),
        ("E3 Wi-Fi in the subnet: password not known", |h| h.path("wlo1").password = WifiPassword::NotKnown),
        ("E3 Wi-Fi in the subnet: no password", |h| h.path("wlo1").password = WifiPassword::No),
        ("E4 router of the cable not known", |h| h.path("eth0").gateway_ip = None),
        ("E4 router of the Wi-Fi in the subnet not known", |h| h.path("wlo1").gateway_ip = None),
        ("E4 router of the route not known", |h| h.path("eth0").route_gateway_ip = None),
        ("E4 the peer is the router of the Wi-Fi in the subnet", |h| h.path("wlo1").gateway_ip = Some(ip4(DEVICE))),
        ("E4 the peer is the router of the route, another one is configured", |h| h.path("eth0").route_gateway_ip = Some(ip4(DEVICE))),
        ("E5 Wi-Fi in the subnet: SSID not known", |h| h.path("wlo1").ssid = None),
        ("E5 a path that is not home, its address is not in the own-address list", |h| {
            h.own().retain(|a| a.iface != "wlo1");
            h.path("wlo1").ssid = Some("OtherNet".into());
        }),
        ("E5 an interface that is not measured", |h| h.add_addr("usb0", "192.0.2.77", 24)),
        ("E5 a VPN address inside the subnet", |h| h.add_addr("wg0", "192.0.2.200", 32)),
        ("E5 an interface with a larger subnet around it", |h| h.add_addr("br0", "192.0.2.77", 16)),
        ("E5 an interface with a prefix that is not known", |h| {
            h.own().push(OwnAddr { iface: "ppp0".into(), ip: ip4("203.0.113.9"), prefix: None });
        }),
        ("E5 the second address of a path that is not home", |h| {
            h.move_to("wlo1", "198.51.100.11", "198.51.100.1");
            h.path("wlo1").ssid = Some("OtherNet".into());
            h.add_addr("wlo1", "192.0.2.12", 24);
        }),
    ];
    for (case, change) in rows {
        assert!(!everyone(&changed(change), DEVICE, CABLE, "eth0"), "{case}");
    }
}

/// E1 without a token of the service, and the answers of the kernel for E5.
#[test]
fn no_owner_token_and_no_good_route_say_no() {
    let h = d1();
    let req = HomeRequest { host: false, peer: DEVICE.parse().unwrap(), local: CABLE.parse().ok() };
    let route = |iface, via_gateway| Some(RouteBack { iface, via_gateway });
    let rows = [
        ("the interface of the request", Some(OWNER), route("eth0", false), true),
        ("the other home path of the subnet", Some(OWNER), route("wlo1", false), true),
        ("E1 the service has no token", None, route("eth0", false), false),
        ("E5 another interface", Some(OWNER), route("wg0", false), false),
        ("E5 through a gateway", Some(OWNER), route("eth0", true), false),
        ("E5 no answer", Some(OWNER), None, false),
    ];
    for (case, owner, route, want) in rows {
        assert_eq!(h.view().everyone(&req, owner, route), want, "{case}");
    }
}

/// The Wi-Fi of rows D8 and D9: another subnet, not the home network.
fn d8() -> Host {
    changed(|h| {
        h.move_to("wlo1", "198.51.100.11", "198.51.100.1");
        let p = h.path("wlo1");
        (p.ssid, p.gateway_mac, p.password) = (Some("OtherNet".into()), Some(OTHER_ROUTER.into()), WifiPassword::NotKnown);
    })
}

/// The case, the host, the peer, the answer to C and to W.
type Row = (&'static str, Host, &'static str, Option<bool>, Option<bool>);

/// The rows D1-D15: the peer, then the answer to C (the cable address) and to W (the Wi-Fi address).
/// The route back leaves by the interface of the local address, but in D15. `None`: the interface has
/// no address, so there is no request to it.
#[test]
fn d_rows_give_one_answer_for_each_local_address() {
    let d5 = |p: WifiPassword| changed(|h| h.path("wlo1").password = p);
    let guest = changed(|h| h.path("wlo1").ssid = Some("TestNet-guest".into()));
    let other_router = changed(|h| h.path("wlo1").gateway_mac = Some(OTHER_ROUTER.into()));
    let cable_away = changed(|h| h.path("eth0").gateway_mac = Some(OTHER_ROUTER.into()));
    let wifi_down = changed(|h| h.no_ipv4("wlo1"));
    let cable_down = changed(|h| h.no_ipv4("eth0"));
    let mac_lost = |iface: &'static str| changed(|h| h.path(iface).gateway_mac = None);
    let tether = changed(|h| h.add_addr("usb0", "192.0.2.77", 24));
    let with_vpn = changed(|h| (h.add_addr("wg0", "203.0.113.129", 25), h.add_addr("docker0", "198.51.100.129", 25)).0);
    let old = changed(|h| h.now += 15_100_000_000);
    let (yes, no) = (Some(true), Some(false));
    #[rustfmt::skip]
    let rows: Vec<Row> = vec![
        ("D1 LAN device", d1(), DEVICE, yes, yes),
        ("D2 own address C", d1(), CABLE, no, no),
        ("D2 own address W", d1(), WIFI, no, no),
        ("D2 another own address", with_vpn.clone(), "203.0.113.129", no, no),
        ("D3 loopback", d1(), "127.0.0.1", no, no),
        ("D4 the router", d1(), "192.0.2.1", no, no),
        ("D5 Wi-Fi security not known, unknown AKM", d5(WifiPassword::NotKnown), DEVICE, no, no),
        ("D5 Wi-Fi Open, OWE or WEP", d5(WifiPassword::No), DEVICE, no, no),
        ("D6 Wi-Fi is a guest SSID", guest, DEVICE, no, no),
        ("D6 Wi-Fi has another router", other_router, DEVICE, no, no),
        ("D7 cable is not home", cable_away, DEVICE, no, no),
        ("D8 Wi-Fi in another subnet, not home", d8(), DEVICE, yes, no),
        ("D9 peer in the subnet of that Wi-Fi", d8(), "198.51.100.50", no, no),
        ("D10 Wi-Fi without IPv4", wifi_down.clone(), DEVICE, yes, None),
        ("D11 cable without IPv4", cable_down, DEVICE, None, yes),
        ("D12 a third interface overlaps", tether, DEVICE, no, no),
        ("D13 router MAC of the cable not known", mac_lost("eth0"), DEVICE, no, no),
        ("D13 router MAC of the Wi-Fi not known", mac_lost("wlo1"), DEVICE, no, no),
        ("D13 facts older than 15 s", old, DEVICE, no, no),
        ("D14 other subnet", with_vpn.clone(), "203.0.113.50", no, no),
        ("D14 VPN", with_vpn.clone(), "203.0.113.130", no, no),
        ("D14 container", with_vpn, "198.51.100.130", no, no),
        ("D14 IPv6", d1(), "2001:db8::50", no, no),
    ];
    for (case, mut h, peer, to_c, to_w) in rows {
        for (iface, want) in [("eth0", to_c), ("wlo1", to_w)] {
            let local = h.path(iface).ip.map(|ip| ip.to_string());
            let got = local.map(|l| everyone(&h, peer, &l, iface));
            assert_eq!(got, want, "{case}: to {iface}");
        }
    }
    // D15: the route to the peer leaves by a VPN with a more specific route.
    for (case, h, locals) in [("D1", d1(), &[CABLE, WIFI][..]), ("D8", d8(), &[CABLE]), ("D10", wifi_down, &[CABLE])] {
        for local in locals {
            assert!(!everyone(&h, DEVICE, local, "wg0"), "D15 as {case}: to {local}");
        }
    }
}
