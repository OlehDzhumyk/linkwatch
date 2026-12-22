//! "Full access for everyone": each of E1-E7 false alone, and the state table D1-D15 of §6 with one
//! row for each local address.

use super::*;
use Refusal::{ChoiceOff, NotDirect, NotFromHome, OtherInterface, OtherOrigin, Router, WifiPassword as Password};

/// A good request from `peer` to `local`.
fn ask(peer: &str, local: &str) -> EveryoneAsk<'static> {
    let request = HomeRequest { host: false, peer: peer.parse().unwrap(), local: local.parse().ok() };
    EveryoneAsk { request, owner: Some(OWNER), direct: true, same_origin: true }
}

/// Asks for a request from `peer` to `local`; the route back leaves by `route` without a gateway.
fn everyone(h: &Host, peer: &str, local: &str, route: &str) -> Result<(), Refusal> {
    h.view().everyone(&ask(peer, local), Some(RouteBack { iface: route, via_gateway: false }))
}

/// One fact is wrong in each row, all others are the ones of D1. The request goes to the cable address.
/// Without a route the answer is the same: the kernel is asked only when nothing else is wrong.
#[test]
fn each_condition_alone_says_no() {
    assert_eq!(everyone(&d1(), DEVICE, CABLE, "eth0"), Ok(()), "nothing is wrong");
    type Change = fn(&mut Host);
    let rows: &[(&str, Refusal, Change)] = &[
        ("E1 the choice is off", ChoiceOff, |h| h.record.as_mut().unwrap().everyone_for = None),
        ("E1 the choice of another owner token", ChoiceOff, |h| h.record.as_mut().unwrap().everyone_for = Some("fedcba9876543210".into())),
        ("E1 home mode is off", ChoiceOff, |h| h.record.as_mut().unwrap().enabled = false),
        ("E1 no record", ChoiceOff, |h| h.record = None),
        ("E2 the path is away", NotFromHome, |h| h.path("eth0").gateway_mac = Some(OTHER_ROUTER.into())),
        ("E2 the router MAC is the placeholder", NotFromHome, |h| h.path("eth0").gateway_mac = Some(HIDDEN.into())),
        ("E1 the router MAC is the placeholder, in the record too", ChoiceOff, |h| h.hide_routers()),
        ("E2 own addresses not known", NotFromHome, |h| h.facts.own_addrs = None),
        ("E3 Wi-Fi in the subnet: password not known", Password, |h| h.path("wlo1").password = WifiPassword::NotKnown),
        ("E3 Wi-Fi in the subnet: no password", Password, |h| h.path("wlo1").password = WifiPassword::No),
        ("E4 router of the cable not known", Router, |h| h.path("eth0").gateway_ip = None),
        ("E4 router of the Wi-Fi in the subnet not known", Router, |h| h.path("wlo1").gateway_ip = None),
        ("E4 router of the route not known", Router, |h| h.path("eth0").route_gateway_ip = None),
        ("E4 the peer is the router of the Wi-Fi in the subnet", Router, |h| h.path("wlo1").gateway_ip = Some(ip4(DEVICE))),
        ("E4 the peer is the router of the route, another one is configured", Router, |h| {
            h.path("eth0").route_gateway_ip = Some(ip4(DEVICE))
        }),
        ("E5 Wi-Fi in the subnet: SSID not known", OtherInterface, |h| h.path("wlo1").ssid = None),
        ("E5 a path that is not home, its address is not in the own-address list", OtherInterface, |h| {
            h.own().retain(|a| a.iface != "wlo1");
            h.path("wlo1").ssid = Some("OtherNet".into());
        }),
        ("E5 an interface that is not measured", OtherInterface, |h| h.add_addr("usb0", "192.0.2.77", 24)),
        ("E5 a VPN address inside the subnet", OtherInterface, |h| h.add_addr("wg0", "192.0.2.200", 32)),
        ("E5 an interface with a larger subnet around it", OtherInterface, |h| h.add_addr("br0", "192.0.2.77", 16)),
        ("E5 an interface with a prefix that is not known", OtherInterface, |h| {
            h.own().push(OwnAddr { iface: "ppp0".into(), ip: ip4("203.0.113.9"), prefix: None });
        }),
        ("E5 the second address of a path that is not home", OtherInterface, |h| {
            h.move_to("wlo1", "198.51.100.11", "198.51.100.1");
            h.path("wlo1").ssid = Some("OtherNet".into());
            h.add_addr("wlo1", "192.0.2.12", 24);
        }),
    ];
    for (case, refusal, change) in rows {
        let h = changed(change);
        assert_eq!(everyone(&h, DEVICE, CABLE, "eth0"), Err(*refusal), "{case}");
        assert_eq!(h.view().everyone(&ask(DEVICE, CABLE), None), Err(*refusal), "{case}, before the route is asked");
    }
}

/// What the web layer gives: E1 without a token, a host request, E6, E7, and the answers of the kernel
/// for E5.
#[test]
fn a_wrong_request_and_a_wrong_route_say_no() {
    let h = d1();
    let good = || ask(DEVICE, CABLE);
    let host = HomeRequest { host: true, ..good().request };
    let route = |iface, via_gateway| Some(RouteBack { iface, via_gateway });
    let eth0 = route("eth0", false);
    let rows = [
        ("the interface of the request", good(), eth0, Ok(())),
        ("the other home path of the subnet", good(), route("wlo1", false), Ok(())),
        ("E1 the service has no token", EveryoneAsk { owner: None, ..good() }, eth0, Err(ChoiceOff)),
        ("E2 a host request has its own way in", EveryoneAsk { request: host, ..good() }, eth0, Err(NotFromHome)),
        ("E6 a wrong Host or a proxy", EveryoneAsk { direct: false, ..good() }, eth0, Err(NotDirect)),
        ("E7 a change from another page", EveryoneAsk { same_origin: false, ..good() }, eth0, Err(OtherOrigin)),
        ("E5 another interface", good(), route("wg0", false), Err(Refusal::Route)),
        ("E5 through a gateway", good(), route("eth0", true), Err(Refusal::Route)),
        ("E5 no answer", good(), None, Err(Refusal::Route)),
    ];
    for (case, ask, route, want) in rows {
        assert_eq!(h.view().everyone(&ask, route), want, "{case}");
    }
}

/// The path of a request of the home network: its gateway is the only target of a probe without a key.
#[test]
fn the_home_path_is_the_one_of_the_request() {
    let of = |h: &Host, host: bool, peer: &str, local: &str| {
        h.view().home_path(&HomeRequest { host, ..ask(peer, local).request }).map(|p| (p.iface.clone(), p.gateway_ip))
    };
    let router = Some(ip4("192.0.2.1"));
    let old = changed(|h| h.now += 15_100_000_000);
    let no_gateway = changed(|h| h.path("eth0").gateway_ip = None);
    let rows = [
        ("the cable", d1(), false, DEVICE, CABLE, Some(("eth0", router))),
        ("the Wi-Fi", d1(), false, DEVICE, WIFI, Some(("wlo1", router))),
        ("the gateway is not known", no_gateway, false, DEVICE, CABLE, Some(("eth0", None))),
        ("the cable, the Wi-Fi is elsewhere", d8(), false, DEVICE, CABLE, Some(("eth0", router))),
        ("a Wi-Fi that is not home", d8(), false, "198.51.100.50", "198.51.100.11", None),
        ("an own address", d1(), false, WIFI, CABLE, None),
        ("old facts", old, false, DEVICE, CABLE, None),
        ("a host request", d1(), true, DEVICE, CABLE, None),
    ];
    for (case, h, host, peer, local, want) in rows {
        assert_eq!(of(&h, host, peer, local), want.map(|(iface, gateway)| (iface.to_string(), gateway)), "{case}");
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
            let got = local.map(|l| everyone(&h, peer, &l, iface).is_ok());
            assert_eq!(got, want, "{case}: to {iface}");
        }
    }
    // D15: the route to the peer leaves by a VPN with a more specific route.
    for (case, h, locals) in [("D1", d1(), &[CABLE, WIFI][..]), ("D8", d8(), &[CABLE]), ("D10", wifi_down, &[CABLE])] {
        for local in locals {
            assert_eq!(everyone(&h, DEVICE, local, "wg0"), Err(Refusal::Route), "D15 as {case}: to {local}");
        }
    }
}
