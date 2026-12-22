//! The rows H1-H8 and the four request rules of docs/design/home-mode.md §6. `everyone` has the rows
//! E1-E7 and D1-D15. Documentation values only: 192.0.2.0/24 is the home, 198.51.100.0/24 another
//! network, TestNet the home SSID.

mod everyone;
mod setup;

use super::*;
use crate::model::{OwnAddr, ScanBss, WifiPassword};

const ROUTER: &str = "00:00:5e:00:53:01";
const OTHER_ROUTER: &str = "00:00:5e:00:53:02";
/// The constant that macOS gives in place of the router MAC (task 0648).
const HIDDEN: &str = "02:00:00:00:00:00";
const AP: &str = "00:00:5e:00:53:a0";
const OWNER: &str = "0123456789abcdef";
const CABLE: &str = "192.0.2.10";
const WIFI: &str = "192.0.2.11";
const DEVICE: &str = "192.0.2.50";
/// The time of the read; the tests ask at this time unless they say so.
const READ_NS: u64 = 1_000_000_000_000;

fn ip4(s: &str) -> Ipv4Addr {
    s.parse().unwrap()
}

/// A host at one moment, and the record.
#[derive(Clone)]
struct Host {
    record: Option<HomeRecord>,
    facts: HomeFacts,
    scans: BTreeMap<String, ScanReport>,
    now: u64,
}

impl Host {
    fn view(&self) -> HomeView<'_> {
        HomeView { record: self.record.as_ref(), facts: &self.facts, scans: &self.scans, now_boot_ns: self.now }
    }

    fn path(&mut self, iface: &str) -> &mut HomePath {
        self.facts.paths.iter_mut().find(|p| p.iface == iface).unwrap()
    }

    fn own(&mut self) -> &mut Vec<OwnAddr> {
        self.facts.own_addrs.as_mut().unwrap()
    }

    /// Gives `iface` one more address.
    fn add_addr(&mut self, iface: &str, ip: &str, prefix: u8) {
        self.own().push(OwnAddr { iface: iface.into(), ip: ip4(ip), prefix: Some(prefix) });
    }

    /// Moves `iface` to one address in another subnet with its own router.
    fn move_to(&mut self, iface: &str, ip: &str, router: &str) {
        self.own().retain(|a| a.iface != iface);
        self.add_addr(iface, ip, 24);
        let p = self.path(iface);
        (p.ip, p.gateway_ip, p.route_gateway_ip) = (Some(ip4(ip)), Some(ip4(router)), Some(ip4(router)));
    }

    fn save_router(&mut self, mac: &str) {
        self.record.as_mut().unwrap().gateway_mac = Some(mac.into());
    }

    /// The record and each path have the placeholder.
    fn hide_routers(&mut self) {
        self.save_router(HIDDEN);
        self.facts.paths.iter_mut().for_each(|p| p.gateway_mac = Some(HIDDEN.into()));
    }

    /// Takes the IPv4 address of `iface` away, as a path that is down.
    fn no_ipv4(&mut self, iface: &str) {
        self.own().retain(|a| a.iface != iface);
        let p = self.path(iface);
        *p = HomePath { ip: None, prefix: None, gateway_ip: None, route_gateway_ip: None, gateway_mac: None, ..p.clone() };
    }

    fn scan(&mut self, bssid: &str, security: Option<&str>) {
        let bss = vec![ScanBss { bssid: bssid.into(), security: security.map(Into::into), ..Default::default() }];
        self.scans.insert("wlo1".into(), ScanReport { iface: "wlo1".into(), bss, ..Default::default() });
    }
}

fn path(iface: &str, role: IfaceRole, ip: &str) -> HomePath {
    let wifi = role == IfaceRole::Wifi;
    HomePath {
        iface: iface.into(),
        role,
        ip: Some(ip4(ip)),
        prefix: Some(24),
        gateway_ip: Some(ip4("192.0.2.1")),
        route_gateway_ip: Some(ip4("192.0.2.1")),
        gateway_mac: Some(ROUTER.into()),
        gateway_permanent: false,
        ssid: wifi.then(|| "TestNet".into()),
        bssid: wifi.then(|| AP.into()),
        password: if wifi { WifiPassword::Yes } else { WifiPassword::NotKnown },
    }
}

/// Row D1: cable and Wi-Fi are at home in one subnet, the choice "everyone" is on.
fn d1() -> Host {
    let record = HomeRecord::default().turned_on(ROUTER.into(), vec!["TestNet".into()], "2026-12-22".into());
    let paths = vec![path("eth0", IfaceRole::Ethernet, CABLE), path("wlo1", IfaceRole::Wifi, WIFI)];
    let mut h = Host {
        record: Some(HomeRecord { everyone_for: Some(OWNER.into()), ..record }),
        facts: HomeFacts { read_boot_ns: Some(READ_NS), paths, own_addrs: Some(Vec::new()), everyone_on: true },
        scans: BTreeMap::new(),
        now: READ_NS,
    };
    h.add_addr("lo", "127.0.0.1", 8);
    h.add_addr("eth0", CABLE, 24);
    h.add_addr("wlo1", WIFI, 24);
    h
}

fn changed(change: impl FnOnce(&mut Host)) -> Host {
    let mut h = d1();
    change(&mut h);
    h
}

use HomeState::{Away, Home, Off, RouterChanged, Unknown};

#[test]
fn h_rows_give_the_state_of_a_path() {
    type Change = fn(&mut Host);
    let rows: &[(&str, &str, Change, HomeState)] = &[
        ("H1 no record, or a bad one", "eth0", |h| h.record = None, Off),
        ("H1 home mode off", "eth0", |h| h.record.as_mut().unwrap().enabled = false, Off),
        ("H2 MAC unknown, same gateway IP and subnet: cable", "eth0", |h| h.path("eth0").gateway_mac = None, Unknown),
        ("H2 MAC unknown, same gateway IP and subnet: Wi-Fi", "wlo1", |h| h.path("wlo1").gateway_mac = None, Unknown),
        ("H2 incomplete ARP entry", "eth0", |h| h.path("eth0").gateway_mac = Some("00:00:00:00:00:00".into()), Unknown),
        ("H2 the placeholder of macOS", "eth0", |h| h.path("eth0").gateway_mac = Some(HIDDEN.into()), Unknown),
        ("H2 the placeholder of macOS: Wi-Fi", "wlo1", |h| h.path("wlo1").gateway_mac = Some(HIDDEN.into()), Unknown),
        ("H1 the placeholder in the record", "eth0", |h| h.save_router(HIDDEN), Off),
        ("H1 the placeholder in the record: Wi-Fi", "wlo1", |h| h.save_router(HIDDEN), Off),
        ("H1 the placeholder in the record and on the path", "eth0", |h| h.hide_routers(), Off),
        ("H1 the placeholder in the record and on the path: Wi-Fi", "wlo1", |h| h.hide_routers(), Off),
        (
            "H3 a real local MAC",
            "eth0",
            |h| {
                h.save_router("02:11:22:33:44:55");
                h.path("eth0").gateway_mac = Some("02:11:22:33:44:55".into());
            },
            Home,
        ),
        ("H2 facts 15 s old still count", "eth0", |h| h.now += 15_000_000_000, Home),
        ("H2 facts 15.1 s old", "eth0", |h| h.now += 15_100_000_000, Unknown),
        ("H2 facts from the future", "eth0", |h| h.now -= 1, Unknown),
        ("H2 no pass yet", "eth0", |h| h.facts.read_boot_ns = None, Unknown),
        ("H3 cable, MAC equal", "eth0", |_| {}, Home),
        ("H3 the case of the MAC does not count", "eth0", |h| h.path("eth0").gateway_mac = Some(ROUTER.to_uppercase()), Home),
        ("H4 Wi-Fi, security not known (no scan)", "wlo1", |_| {}, Home),
        ("H4 Wi-Fi with a password", "wlo1", |h| h.scan(AP, Some("WPA2")), Home),
        ("H4 the scan has no security", "wlo1", |h| h.scan(AP, None), Home),
        ("H4 open is another access point, not the joined one", "wlo1", |h| h.scan("00:00:5e:00:53:a1", Some("Open")), Home),
        ("H4 joined access point not known", "wlo1", |h| (h.path("wlo1").bssid = None, h.scan(AP, Some("Open"))).0, Home),
        ("H5 guest Wi-Fi of the same router", "wlo1", |h| h.path("wlo1").ssid = Some("TestNet-guest".into()), Away),
        ("H5 SSID not known", "wlo1", |h| h.path("wlo1").ssid = None, Away),
        (
            "H5 hidden SSID, also in a bad record",
            "wlo1",
            |h| {
                h.path("wlo1").ssid = Some(String::new());
                h.record.as_mut().unwrap().ssids.push(String::new());
            },
            Away,
        ),
        ("H5 a space makes another SSID", "wlo1", |h| h.path("wlo1").ssid = Some("TestNet ".into()), Away),
        ("H6 home SSID, other router", "wlo1", |h| h.path("wlo1").gateway_mac = Some(OTHER_ROUTER.into()), RouterChanged),
        ("H7 known as Open", "wlo1", |h| h.scan(AP, Some("Open")), Away),
        ("H7 known as OWE", "wlo1", |h| h.scan(AP, Some("OWE")), Away),
        ("H7 known as WEP, BSSID in capitals", "wlo1", |h| h.scan(&AP.to_uppercase(), Some("WEP")), Away),
        ("H8 cable, other router", "eth0", |h| h.path("eth0").gateway_mac = Some(OTHER_ROUTER.into()), Away),
        (
            "H8 Wi-Fi, other SSID and router",
            "wlo1",
            |h| {
                let p = h.path("wlo1");
                (p.ssid, p.gateway_mac) = (Some("OtherNet".into()), Some(OTHER_ROUTER.into()));
            },
            Away,
        ),
        ("H8 neither cable nor Wi-Fi, MAC equal", "eth0", |h| h.path("eth0").role = IfaceRole::Other, Away),
    ];
    for (case, iface, change, want) in rows {
        let mut h = changed(change);
        let p = h.path(iface).clone();
        assert_eq!(h.view().path_state(&p), *want, "{case}");
    }
}

/// The state of a request from `peer` to `local` (empty: not known).
fn asks(h: &Host, host: bool, peer: &str, local: &str) -> HomeState {
    h.view().request_state(&HomeRequest { host, peer: peer.parse().unwrap(), local: local.parse().ok() })
}

#[test]
fn request_rules_give_the_state_of_a_request() {
    let both = d1();
    // The Wi-Fi is a guest network of the same router, in another subnet.
    let guest_wifi = changed(|h| {
        h.move_to("wlo1", "198.51.100.11", "198.51.100.1");
        h.path("wlo1").ssid = Some("TestNet-guest".into());
    });
    let vpn = changed(|h| h.add_addr("wg0", "203.0.113.129", 25));
    let bridge = changed(|h| h.add_addr("docker0", "198.51.100.129", 25));
    let no_list = changed(|h| h.facts.own_addrs = None);
    let two_addrs = changed(|h| (h.add_addr("eth0", "192.0.2.12", 24), h.add_addr("eth0", "203.0.113.5", 24)).0);
    let one_ip_twice = changed(|h| h.add_addr("br0", CABLE, 24));
    let old = changed(|h| h.now += 15_100_000_000);
    #[rustfmt::skip]
    let rows: Vec<(&str, &Host, &str, &str, HomeState)> = vec![
        ("cable", &both, DEVICE, CABLE, Home),
        ("Wi-Fi", &both, DEVICE, WIFI, Home),
        ("the path of the local address decides: cable", &guest_wifi, DEVICE, CABLE, Home),
        ("the path of the local address decides: guest Wi-Fi", &guest_wifi, "198.51.100.50", "198.51.100.11", Away),
        ("peer of the other subnet", &guest_wifi, "198.51.100.50", CABLE, Away),
        ("VPN client", &vpn, "203.0.113.130", "203.0.113.129", Away),
        ("VPN client to the LAN address", &vpn, "203.0.113.130", CABLE, Away),
        ("container on the bridge", &bridge, "198.51.100.130", "198.51.100.129", Away),
        ("container to the LAN address", &bridge, "198.51.100.130", CABLE, Away),
        ("proxy to loopback", &both, "127.0.0.1", "127.0.0.1", Away),
        ("proxy to loopback from another loopback address", &both, "127.0.0.2", "127.0.0.1", Away),
        ("proxy to the LAN address", &both, CABLE, CABLE, Away),
        ("one own address to the other", &both, WIFI, CABLE, Away),
        ("an own address of an interface that is not measured", &vpn, "203.0.113.129", CABLE, Away),
        ("own addresses not known", &no_list, DEVICE, CABLE, Away),
        ("local address not known", &both, DEVICE, "", Away),
        ("local address of no interface", &both, DEVICE, "192.0.2.99", Away),
        ("the second address of the cable in its subnet", &two_addrs, DEVICE, "192.0.2.12", Home),
        ("the second address of the cable in another subnet", &two_addrs, "203.0.113.50", "203.0.113.5", Away),
        ("LAN device to that second address", &two_addrs, DEVICE, "203.0.113.5", Away),
        ("two interfaces have the local address", &one_ip_twice, DEVICE, CABLE, Away),
        ("IPv6", &both, "2001:db8::50", "2001:db8::10", Away),
        ("IPv6 loopback", &both, "::1", "::1", Away),
        ("IPv4-mapped LAN device", &both, "::ffff:192.0.2.50", "::ffff:192.0.2.10", Home),
        ("IPv4-mapped own address", &both, "::ffff:192.0.2.11", "::ffff:192.0.2.10", Away),
        ("IPv4-mapped loopback", &both, "::ffff:127.0.0.1", "::ffff:127.0.0.1", Away),
        ("old facts", &old, DEVICE, CABLE, Unknown),
    ];
    for (case, h, peer, local, want) in rows {
        assert_eq!(asks(h, false, peer, local), want, "{case}");
        let off = Host { record: None, ..h.clone() };
        assert_eq!((asks(&off, false, peer, local), asks(&off, true, peer, local)), (Off, Off), "home mode off: {case}");
    }
}

/// Rule 1: a host request over loopback gets the best state of all paths, not `away`.
#[test]
fn a_host_request_gets_the_best_state_of_all_paths() {
    let away = |h: &mut Host| h.path("eth0").gateway_mac = Some(OTHER_ROUTER.into());
    let new_router = |h: &mut Host| h.path("wlo1").gateway_mac = Some(OTHER_ROUTER.into());
    let no_mac = |h: &mut Host| h.path("wlo1").gateway_mac = None;
    let rows = [
        ("one path home, the other away", changed(away), Home),
        ("router changed before away", changed(|h| (away(h), new_router(h)).0), RouterChanged),
        ("away before unknown", changed(|h| (away(h), no_mac(h)).0), Away),
        ("all unknown", changed(|h| h.now += 15_100_000_000), Unknown),
        ("no path", changed(|h| h.facts.paths.clear()), Unknown),
        ("own addresses not known", changed(|h| h.facts.own_addrs = None), Home),
    ];
    for (case, h, want) in rows {
        for (peer, local) in [("127.0.0.1", "127.0.0.1"), ("::1", "::1"), (CABLE, CABLE)] {
            assert_eq!(asks(&h, true, peer, local), want, "{case}, {peer}");
        }
    }
}
