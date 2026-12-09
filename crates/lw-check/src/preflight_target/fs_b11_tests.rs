//! B11 of docs/FAILURE-SCENARIOS.md: both interfaces in one subnet. The lines of `check` about the
//! sysctl values (fake `/proc` tree) and about the gateway MAC of each path. Placeholders only.

use super::*;
use crate::{Level, host, preflight_net};
use std::path::PathBuf;

/// The sysctl file that the package installs.
const PACKAGE_SYSCTL: &str = include_str!("../../../../deploy/90-linkwatch.conf");

fn package_value(key: &str) -> String {
    let line = PACKAGE_SYSCTL.lines().find_map(|l| l.strip_prefix(key)?.trim().strip_prefix('='));
    line.unwrap_or_else(|| panic!("the package does not set {key}")).trim().to_string()
}

fn ifaces() -> [(String, IfaceRole); 2] {
    [("wlo1".into(), IfaceRole::Wifi), ("eth0".into(), IfaceRole::Ethernet)]
}

/// The `rp_filter` lines for the values of `conf/all`, `conf/wlo1` and `conf/eth0`.
fn rp_filter_lines(values: [&str; 3], shared_subnet: bool) -> Vec<(String, Level, bool)> {
    let root: PathBuf = std::env::temp_dir().join(format!("lw-b11-{}", uuid::Uuid::new_v4()));
    for (dir, value) in ["all", "wlo1", "eth0"].into_iter().zip(values) {
        let conf = root.join("proc/sys/net/ipv4/conf").join(dir);
        std::fs::create_dir_all(&conf).unwrap();
        std::fs::write(conf.join("rp_filter"), value).unwrap();
    }
    for (name, _) in ifaces() {
        std::fs::create_dir_all(root.join("sys/class/net").join(name)).unwrap();
    }
    let items = host::checks(&root, &ifaces(), &host::Ctx { shared_subnet, ..Default::default() });
    std::fs::remove_dir_all(&root).unwrap();
    items.into_iter().filter(|i| i.name.starts_with("rp_filter")).map(|i| (i.name, i.level, i.fix.is_some())).collect()
}

#[test]
fn fs_b11_check_reports_strict_rp_filter_when_two_paths_share_a_subnet() {
    let line = |iface: &str, level| (format!("rp_filter {iface}"), level, level == Level::Fail);
    let (all, default) = (package_value("net.ipv4.conf.all.rp_filter"), package_value("net.ipv4.conf.default.rp_filter"));
    // (case, rp_filter of all, wlo1, eth0; level of wlo1, of eth0)
    let rows = [
        ("strict for all", ["1", "0", "0"], Level::Fail, Level::Fail),
        ("strict on one path", ["0", "1", "0"], Level::Fail, Level::Ok),
        ("the values of the package", [all.as_str(), default.as_str(), default.as_str()], Level::Ok, Level::Ok),
    ];
    for (case, values, wlo1, eth0) in rows {
        assert_eq!(rp_filter_lines(values, true), [line("wlo1", wlo1), line("eth0", eth0)], "{case}");
    }
    assert_eq!(rp_filter_lines(["1", "1", "1"], false), [], "paths in different subnets: no line");
}

/// The ARP values come from the real `/proc` of the test host, so the level follows the host.
#[test]
fn fs_b11_check_has_an_arp_line_only_when_two_paths_share_a_subnet() {
    let subnet = |third| u32::from(std::net::Ipv4Addr::new(192, 0, third, 0));
    let mut out = Vec::new();
    assert!(!preflight_net::arp_same_subnet(&[("wlo1".into(), subnet(2)), ("eth0".into(), subnet(3))], &mut out));
    assert!(out.is_empty(), "different subnets: no line");
    assert!(preflight_net::arp_same_subnet(&[("wlo1".into(), subnet(2)), ("eth0".into(), subnet(2))], &mut out));
    let [arp] = &out[..] else { panic!("one line, not {}", out.len()) };
    assert_eq!((arp.name.as_str(), arp.code), ("arp (same subnet)", "path_isolation"));
    let ignore = package_value("net.ipv4.conf.all.arp_ignore");
    let announce = package_value("net.ipv4.conf.all.arp_announce");
    let as_the_package = arp.detail == format!("arp_ignore={ignore} arp_announce={announce}");
    assert_eq!(arp.level == Level::Ok, as_the_package, "{}", arp.detail);
    assert_eq!(arp.fix.is_none(), as_the_package, "{}", arp.detail);
}

#[test]
fn fs_b11_check_compares_the_gateway_mac_of_the_two_paths() {
    let path = |iface: &str, role, mac: &str| PathTarget {
        iface: iface.into(),
        role,
        gateway_ip: "192.0.2.1".parse().ok(),
        gateway_mac: Some(mac.into()),
        subnet: Some("192.0.2.0/24".into()),
        ssid: None,
    };
    let (a, b) = ("02:00:00:00:00:01", "02:00:00:00:00:02");
    let cfg = Config { data_dir: std::env::temp_dir().join(format!("lw-b11-{}", uuid::Uuid::new_v4())), ..Config::default() };
    for (case, mac_of_wired, warnings) in [
        ("one gateway address, two MACs", b, vec!["wlo1 and eth0 reach different gateways: the paths do not measure one network"]),
        ("one router", a, Vec::new()),
    ] {
        let now = [path("wlo1", IfaceRole::Wifi, a), path("eth0", IfaceRole::Ethernet, mac_of_wired)];
        let got: Vec<_> = items(&cfg, &now, None).into_iter().filter(|i| i.level == Level::Warn).map(|i| i.detail).collect();
        assert_eq!(got, warnings, "{case}");
    }
}
