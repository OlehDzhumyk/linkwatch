//! Tests of the host-isolation preflight checks against a fake `/sys` and `/proc` tree.

use super::*;
use std::fs;

fn tree() -> PathBuf {
    let d = std::env::temp_dir().join(format!("lw-hostcheck-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&d).unwrap();
    d
}

fn w(root: &Path, rel: &str, v: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, v).unwrap();
}

fn find<'a>(items: &'a [Line], name: &str) -> &'a Line {
    items.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("no item {name}"))
}

#[test]
fn rp_filter_uses_max_of_all_and_dev() {
    let r = tree();
    w(&r, "sys/class/net/wlo1/mtu", "1500");
    w(&r, "proc/sys/net/ipv4/conf/all/rp_filter", "0");
    w(&r, "proc/sys/net/ipv4/conf/wlo1/rp_filter", "1");
    let items = checks(&r, &[("wlo1".into(), IfaceRole::Wifi)], &Ctx { shared_subnet: true, ..Default::default() });
    assert_eq!(find(&items, "rp_filter wlo1").level, Level::Fail);
    w(&r, "proc/sys/net/ipv4/conf/all/rp_filter", "2");
    let items = checks(&r, &[("wlo1".into(), IfaceRole::Wifi)], &Ctx { shared_subnet: true, ..Default::default() });
    assert_eq!(find(&items, "rp_filter wlo1").level, Level::Ok);
    let _ = fs::remove_dir_all(r);
}

#[test]
fn wired_half_duplex_and_crc() {
    let r = tree();
    w(&r, "sys/class/net/enp1s0/speed", "100");
    w(&r, "sys/class/net/enp1s0/duplex", "half");
    w(&r, "sys/class/net/enp1s0/statistics/rx_crc_errors", "12");
    w(&r, "sys/class/net/enp1s0/carrier_changes", "4");
    let items = checks(&r, &[("enp1s0".into(), IfaceRole::Ethernet)], &Ctx::default());
    assert_eq!(find(&items, "cable enp1s0").level, Level::Fail);
    assert_eq!(find(&items, "nic errors enp1s0").level, Level::Warn);
    w(&r, "sys/class/net/enp1s0/speed", "1000");
    w(&r, "sys/class/net/enp1s0/duplex", "full");
    w(&r, "sys/class/net/enp1s0/statistics/rx_crc_errors", "0");
    let items = checks(&r, &[("enp1s0".into(), IfaceRole::Ethernet)], &Ctx::default());
    assert_eq!(find(&items, "cable enp1s0").level, Level::Ok);
    assert_eq!(find(&items, "nic errors enp1s0").level, Level::Ok);
    let _ = fs::remove_dir_all(r);
}

/// The text of the wired lines (task 0422). Without a carrier there is no speed line.
#[test]
fn the_wired_lines_keep_their_text() {
    let r = tree();
    w(&r, "sys/class/net/enp1s0/speed", "100\n");
    w(&r, "sys/class/net/enp1s0/duplex", "full\n");
    w(&r, "sys/class/net/enp1s0/statistics/rx_crc_errors", "12\n");
    w(&r, "sys/class/net/enp1s0/statistics/rx_frame_errors", "3\n");
    w(&r, "sys/class/net/enp1s0/carrier_changes", "4\n");
    let eth = [("enp1s0".to_string(), IfaceRole::Ethernet)];
    let items = checks(&r, &eth, &Ctx::default());
    assert_eq!(find(&items, "cable enp1s0").detail, "100 Mbit/s, full duplex");
    assert_eq!(find(&items, "nic errors enp1s0").detail, "rx_crc_errors=12 rx_frame_errors=3 carrier_changes=4 (since boot)");
    w(&r, "sys/class/net/enp1s0/speed", "-1\n");
    fs::remove_file(r.join("sys/class/net/enp1s0/carrier_changes")).unwrap();
    let items = checks(&r, &eth, &Ctx::default());
    assert!(items.iter().all(|i| i.name != "cable enp1s0"), "no carrier: no speed line");
    let counts = "rx_crc_errors=12 rx_frame_errors=3 carrier_changes=not read (since boot)";
    assert_eq!(find(&items, "nic errors enp1s0").detail, counts, "the counts stay without a carrier");
    let _ = fs::remove_dir_all(r);
}

/// Task 0633: a counter that is absent or not a number reads "not read", never 0 or `ok`, and a
/// count of 0 does not say that the cable is good.
#[test]
fn an_absent_error_count_is_not_zero() {
    const ZERO: &str = "; 0 does not prove that the cable is good: some network cards do not count these errors";
    // rx_crc_errors, rx_frame_errors, carrier_changes (None: no file); level, detail before " (since boot)", note.
    type Row = ([Option<&'static str>; 3], Level, &'static str, &'static str);
    let rows: [Row; 8] = [
        ([None, None, None], Level::Info, "rx_crc_errors=not read rx_frame_errors=not read carrier_changes=not read", ""),
        ([None, Some("0"), Some("4")], Level::Info, "rx_crc_errors=not read rx_frame_errors=0 carrier_changes=4", ZERO),
        ([None, Some("3"), Some("4")], Level::Warn, "rx_crc_errors=not read rx_frame_errors=3 carrier_changes=4", ""),
        ([Some(""), None, Some("4")], Level::Info, "rx_crc_errors=not read rx_frame_errors=not read carrier_changes=4", ""),
        ([Some("n/a\n"), None, Some("4")], Level::Info, "rx_crc_errors=not read rx_frame_errors=not read carrier_changes=4", ""),
        ([Some("0\n"), Some("0\n"), Some("0")], Level::Ok, "rx_crc_errors=0 rx_frame_errors=0 carrier_changes=0", ZERO),
        ([Some("0"), None, Some("4")], Level::Ok, "rx_crc_errors=0 rx_frame_errors=not read carrier_changes=4", ZERO),
        ([Some("1"), None, None], Level::Warn, "rx_crc_errors=1 rx_frame_errors=not read carrier_changes=not read", ""),
    ];
    for (files, level, counts, note) in rows {
        let r = tree();
        w(&r, "sys/class/net/enp1s0/speed", "1000");
        w(&r, "sys/class/net/enp1s0/duplex", "full");
        for (name, value) in ["statistics/rx_crc_errors", "statistics/rx_frame_errors", "carrier_changes"].iter().zip(files) {
            if let Some(v) = value {
                w(&r, &format!("sys/class/net/enp1s0/{name}"), v);
            }
        }
        let items = checks(&r, &[("enp1s0".into(), IfaceRole::Ethernet)], &Ctx::default());
        let line = find(&items, "nic errors enp1s0");
        assert_eq!((line.level, line.detail.as_str()), (level, format!("{counts} (since boot){note}").as_str()), "{files:?}");
        assert_eq!(line.fix.is_some(), level == Level::Warn, "{files:?}");
        let uk = line.localized(crate::Lang::Uk).detail;
        assert_eq!(uk.matches("не прочитано").count(), counts.matches("not read").count(), "{uk}");
        // A Wi-Fi interface has no such line.
        let items = checks(&r, &[("enp1s0".into(), IfaceRole::Wifi)], &Ctx::default());
        assert!(items.iter().all(|i| i.name != "nic errors enp1s0"));
        let _ = fs::remove_dir_all(r);
    }
}

#[test]
fn random_mac_small_mtu_and_tunnels() {
    let r = tree();
    w(&r, "sys/class/net/wlo1/addr_assign_type", "1");
    w(&r, "sys/class/net/wlo1/mtu", "1400");
    w(&r, "sys/class/net/wg0/operstate", "unknown");
    w(&r, "sys/class/net/tun0/operstate", "down");
    let items = checks(&r, &[("wlo1".into(), IfaceRole::Wifi)], &Ctx::default());
    assert_eq!(find(&items, "mac wlo1").level, Level::Warn);
    assert_eq!(find(&items, "mtu wlo1").level, Level::Warn);
    let t = find(&items, "vpn / tunnels");
    assert_eq!(t.level, Level::Warn);
    assert!(t.detail.contains("wg0") && !t.detail.contains("tun0"), "{}", t.detail);
    let _ = fs::remove_dir_all(r);
}

#[test]
fn conntrack_levels_and_bridges() {
    let r = tree();
    w(&r, "sys/class/net/docker0/mtu", "1500");
    w(&r, "sys/class/net/veth12ab/mtu", "1500");
    w(&r, "proc/sys/net/netfilter/nf_conntrack_count", "950");
    w(&r, "proc/sys/net/netfilter/nf_conntrack_max", "1000");
    let items = checks(&r, &[], &Ctx::default());
    let c = find(&items, "conntrack");
    assert_eq!(c.level, Level::Fail);
    assert!(c.detail.contains("docker0") && c.detail.contains("+1 veth"), "{}", c.detail);
    w(&r, "proc/sys/net/netfilter/nf_conntrack_count", "10");
    assert_eq!(find(&checks(&r, &[], &Ctx::default()), "conntrack").level, Level::Ok);
    let _ = fs::remove_dir_all(r);
}

#[test]
fn two_network_managers_warn() {
    let r = tree();
    w(&r, "proc/101/comm", "NetworkManager\n");
    w(&r, "proc/102/comm", "dhclient\n");
    assert_eq!(find(&checks(&r, &[], &Ctx::default()), "network managers").level, Level::Ok);
    w(&r, "proc/103/comm", "systemd-network\n");
    let n = checks(&r, &[], &Ctx::default());
    let n = find(&n, "network managers");
    assert_eq!(n.level, Level::Warn);
    assert!(n.detail.contains("systemd-networkd"));
    let _ = fs::remove_dir_all(r);
}

#[test]
fn rfkill_bluetooth_and_blocked_wlan() {
    let r = tree();
    w(&r, "sys/class/net/wlo1/mtu", "1500");
    w(&r, "sys/class/rfkill/rfkill0/type", "bluetooth");
    w(&r, "sys/class/rfkill/rfkill0/soft", "0");
    w(&r, "sys/class/rfkill/rfkill0/hard", "0");
    w(&r, "sys/class/rfkill/rfkill1/type", "wlan");
    w(&r, "sys/class/rfkill/rfkill1/name", "phy0");
    w(&r, "sys/class/rfkill/rfkill1/soft", "1");
    w(&r, "sys/class/rfkill/rfkill1/hard", "0");
    let wifi = [("wlo1".to_string(), IfaceRole::Wifi)];
    let items = checks(&r, &wifi, &Ctx { wifi_on_24ghz: true, ..Default::default() });
    assert_eq!(find(&items, "bluetooth").level, Level::Warn);
    assert_eq!(find(&items, "rfkill wlan").level, Level::Fail);
    let items = checks(&r, &wifi, &Ctx::default());
    assert_eq!(find(&items, "bluetooth").level, Level::Ok);
    let _ = fs::remove_dir_all(r);
}

#[test]
fn equal_default_route_metrics_warn() {
    let r = tree();
    let hdr = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n";
    w(
        &r,
        "proc/net/route",
        &format!(
            "{hdr}enp1s0\t00000000\t0100A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\nwlo1\t00000000\t0100A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\nwlo1\t0000A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n"
        ),
    );
    let ifs = [("wlo1".to_string(), IfaceRole::Wifi), ("enp1s0".to_string(), IfaceRole::Ethernet)];
    assert_eq!(find(&checks(&r, &ifs, &Ctx::default()), "default routes").level, Level::Warn);
    w(
        &r,
        "proc/net/route",
        &format!(
            "{hdr}enp1s0\t00000000\t0100A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\nwlo1\t00000000\t0100A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n"
        ),
    );
    let items = checks(&r, &ifs, &Ctx::default());
    let d = find(&items, "default routes");
    assert_eq!(d.level, Level::Ok);
    assert_eq!(d.detail, "metrics enp1s0=100, wlo1=600");
    let _ = fs::remove_dir_all(r);
}

#[test]
fn local_resolver_without_upstream_warns() {
    let r = tree();
    w(&r, "etc/resolv.conf", "nameserver 127.0.0.1\n");
    assert_eq!(find(&checks(&r, &[], &Ctx::default()), "dns resolver").level, Level::Warn);
    let ctx = Ctx { dns_servers_configured: true, ..Default::default() };
    assert_eq!(find(&checks(&r, &[], &ctx), "dns resolver").level, Level::Ok);
    w(&r, "run/systemd/resolve/resolv.conf", "nameserver 192.168.0.1\n");
    assert_eq!(find(&checks(&r, &[], &Ctx::default()), "dns resolver").level, Level::Ok);
    let _ = fs::remove_dir_all(r);
}

#[test]
fn aspm_policy_is_bracketed_word() {
    assert_eq!(aspm_policy("[default] performance powersave"), Some("default"));
    assert_eq!(aspm_policy("default performance [powersupersave]"), Some("powersupersave"));
    assert_eq!(aspm_policy("garbage"), None);
}

#[cfg(unix)]
#[test]
fn usb_autosuspend_warns() {
    let r = tree();
    // sys/class/net/wlx0/device -> usb interface dir; its parent holds power/control.
    w(&r, "sys/bus/usb/devices/1-1/power/control", "auto");
    fs::create_dir_all(r.join("sys/bus/usb/devices/1-1/1-1:1.0")).unwrap();
    fs::create_dir_all(r.join("sys/bus/usb_sub/usb")).unwrap();
    std::os::unix::fs::symlink(r.join("sys/bus/usb_sub/usb"), r.join("sys/bus/usb/devices/1-1/1-1:1.0/subsystem")).unwrap();
    fs::create_dir_all(r.join("sys/class/net/wlx0")).unwrap();
    std::os::unix::fs::symlink(r.join("sys/bus/usb/devices/1-1/1-1:1.0"), r.join("sys/class/net/wlx0/device")).unwrap();
    let items = checks(&r, &[("wlx0".into(), IfaceRole::Wifi)], &Ctx::default());
    let b = find(&items, "bus power wlx0");
    assert_eq!(b.level, Level::Warn);
    assert!(b.detail.starts_with("usb"), "{}", b.detail);
    let _ = fs::remove_dir_all(r);
}

/// Review 0473 f2: with no monitored interface, a dock (a vendor MAC) gets no tethering line and a
/// phone gadget on the same driver (a locally administered MAC) gets one. The line comes only from
/// the rule, not from the monitored list.
#[cfg(unix)]
#[test]
fn a_dock_is_no_tethering_line_and_a_phone_on_the_same_driver_is() {
    let r = tree();
    for (name, mac) in [("enx00e04c6", "00:e0:4c:68:00:01"), ("usb0", "da:4f:1e:00:00:02")] {
        w(&r, &format!("sys/class/net/{name}/type"), "1\n");
        w(&r, &format!("sys/class/net/{name}/address"), &format!("{mac}\n"));
        let dev = r.join(format!("sys/class/net/{name}/device"));
        fs::create_dir_all(&dev).unwrap();
        std::os::unix::fs::symlink("../../../bus/usb/drivers/cdc_ncm", dev.join("driver")).unwrap();
    }
    let lines: Vec<String> =
        checks(&r, &[], &Ctx::default()).into_iter().map(|i| i.into_item().name).filter(|n| n.starts_with("tethering")).collect();
    assert_eq!(lines, ["tethering usb0"], "a dock is a path; a phone gadget is listed");
    let _ = fs::remove_dir_all(r);
}
