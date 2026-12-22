use super::*;
#[cfg(unix)]
use crate::model::PcieErrors;
use crate::model::{EventKind, HostAlertCause, HostAlertKind, HostCounters, PowerSupply, UeventAction, UeventEvent, UeventSubsystem};
use crate::rtnl_events::Received;
use std::collections::VecDeque;

/// A fake `/`.
struct Tree(PathBuf);

impl Tree {
    fn new() -> Self {
        let t = Tree(std::env::temp_dir().join(format!("lw-sense-sentinels-{}", uuid::Uuid::new_v4())));
        std::fs::create_dir_all(&t.0).unwrap();
        t
    }

    fn put(&self, path: &str, text: &str) {
        let p = self.0.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The datagrams that the kernel would send, then silence.
struct Script(VecDeque<Received>);

impl Source for Script {
    fn receive(&mut self) -> anyhow::Result<Received> {
        Ok(self.0.pop_front().unwrap_or(Received::Idle))
    }

    fn now_ns(&self) -> u64 {
        0
    }
}

/// A uevent datagram as the kernel writes it.
fn uevent(action: &str, subsystem: &str, fields: &[&str]) -> Received {
    let mut d = format!("{action}@/devices/x\0ACTION={action}\0DEVPATH=/devices/x\0SUBSYSTEM={subsystem}\0");
    for f in fields {
        d.push_str(f);
        d.push('\0');
    }
    Received::Datagram(d.into_bytes())
}

/// Everything that the datagrams give for the monitored path `wlo1`.
fn events(datagrams: Vec<Received>) -> Vec<EventKind> {
    let t = Tree::new();
    let n = datagrams.len();
    let mut l = Listener::new(Script(datagrams.into()), &t.0, &["wlo1".into()]);
    (0..n).flat_map(|_| l.next_events().unwrap()).collect()
}

fn alerts(events: &[EventKind]) -> Vec<&EventKind> {
    events.iter().filter(|e| matches!(e, EventKind::HostAlert { .. })).collect()
}

fn stored(events: &[EventKind]) -> Vec<&UeventEvent> {
    events.iter().filter_map(|e| if let EventKind::Uevent(u) = e { Some(u) } else { None }).collect()
}

#[test]
fn a_remove_of_a_monitored_interface_is_one_driver_reset_and_one_uevent() {
    let got = events(vec![uevent("remove", "net", &["INTERFACE=wlo1", "IFINDEX=3"])]);
    let [EventKind::HostAlert { alert, iface, cause, .. }] = alerts(&got)[..] else { panic!("one alert: {got:?}") };
    assert_eq!((*alert, iface.as_deref(), *cause), (HostAlertKind::DriverReset, Some("wlo1"), Some(HostAlertCause::Gone)));
    assert_eq!(stored(&got), [&UeventEvent::new(UeventAction::Remove, Some(UeventSubsystem::Net), Some("wlo1"))]);
}

#[test]
fn another_interface_or_a_usb_remove_is_a_uevent_without_an_alert() {
    let got = events(vec![
        uevent("remove", "net", &["INTERFACE=eth7"]),
        uevent("remove", "usb", &["PRODUCT=1234/5678/100", "INTERFACE=255/255/255"]),
        uevent("unbind", "usb", &["DRIVER=r8152"]),
    ]);
    assert!(alerts(&got).is_empty(), "{got:?}");
    let usb = |action, driver: Option<&str>| UeventEvent {
        driver: driver.map(str::to_string),
        ..UeventEvent::new(action, Some(UeventSubsystem::Usb), None)
    };
    assert_eq!(
        stored(&got),
        [
            &UeventEvent::new(UeventAction::Remove, Some(UeventSubsystem::Net), Some("eth7")),
            &usb(UeventAction::Remove, None),
            &usb(UeventAction::Unbind, Some("r8152")),
        ]
    );
}

/// Unix: the driver is a symlink.
#[cfg(unix)]
#[test]
fn a_remove_and_an_add_within_one_second_are_two_uevents_and_one_alert() {
    let t = Tree::new();
    let device = t.0.join("sys/class/net/wlo1/device");
    std::fs::create_dir_all(&device).unwrap();
    std::os::unix::fs::symlink("../drivers/fakewifi", device.join("driver")).unwrap();
    let script = Script(vec![uevent("remove", "net", &["INTERFACE=wlo1"]), uevent("add", "net", &["INTERFACE=wlo1"])].into());
    let mut l = Listener::new(script, &t.0, &["wlo1".into()]);
    // The interface is gone when its removal is read: the driver is the one from the start.
    std::fs::remove_file(device.join("driver")).unwrap();
    let mut got = l.next_events().unwrap();
    got.extend(l.next_events().unwrap());
    assert_eq!(alerts(&got).len(), 1, "{got:?}");
    let seen: Vec<_> = stored(&got).iter().map(|u| (u.action, u.driver.as_deref())).collect();
    assert_eq!(seen, [(UeventAction::Remove, Some("fakewifi")), (UeventAction::Add, Some("fakewifi"))]);
}

#[test]
fn a_burst_is_bounded_and_counted_and_does_not_hide_a_monitored_remove() {
    let mut datagrams: Vec<Received> = (0..100).map(|_| uevent("remove", "usb", &[])).collect();
    datagrams.push(uevent("remove", "net", &["INTERFACE=wlo1"]));
    let t = Tree::new();
    let mut l = Listener::new(Script(datagrams.into()), &t.0, &["wlo1".into()]);
    let got: Vec<EventKind> = (0..101).flat_map(|_| l.next_events().unwrap()).collect();
    assert_eq!((stored(&got).len(), alerts(&got).len()), (61, 1));
    let lost = l.flush();
    assert_eq!(stored(&lost).iter().map(|u| (u.action, u.lost)).collect::<Vec<_>>(), [(UeventAction::Gap, Some(40))]);
}

#[test]
fn a_veth_pair_is_dropped_and_a_name_made_from_a_mac_gets_its_alias() {
    let got = events(vec![
        uevent("add", "net", &["INTERFACE=veth1a2b3c"]),
        uevent("add", "net", &["INTERFACE=enx020000000001"]),
        uevent("change", "net", &["INTERFACE=eth7"]),
        uevent("remove", "block", &[]),
    ]);
    assert_eq!(stored(&got).iter().map(|u| u.iface.as_deref()).collect::<Vec<_>>(), [Some("eth-usb")]);
}

/// A tunnel interface as sysfs shows it: no device behind it.
fn tunnel(t: &Tree, name: &str) {
    t.put(&format!("sys/class/net/{name}/type"), "65534\n");
    t.put(&format!("sys/class/net/{name}/operstate"), "unknown\n");
}

fn read(t: &Tree, egress: &'static [&'static str]) -> RunCounters {
    let mut s = Sentinels::new(&t.0, vec!["wlo1".into()]).with_egress(|| Some(egress.iter().map(|e| e.to_string()).collect()));
    let mut out = RunCounters::default();
    s.add(1_000_000_000, &mut out);
    out
}

#[test]
fn a_tunnel_with_the_default_route_is_an_active_vpn() {
    let t = Tree::new();
    tunnel(&t, "tun0");
    let through = read(&t, &["tun0"]).host;
    assert_eq!((through.tunnel_up, through.vpn_active), (Some(true), Some(true)));
    let beside = read(&t, &["wlo1"]).host;
    assert_eq!((beside.tunnel_up, beside.vpn_active), (Some(true), Some(false)), "up, and not used for the internet");
}

#[test]
fn no_rfkill_directory_is_unknown_and_not_seen() {
    let t = Tree::new();
    let none = read(&t, &[]);
    assert_eq!(none.host.rfkill, None);
    assert!(none.not_seen.iter().any(|n| n == "rfkill"), "{:?}", none.not_seen);
    std::fs::create_dir_all(t.0.join("sys/class/rfkill")).unwrap();
    let no_radio = read(&t, &[]);
    assert_eq!(no_radio.host.rfkill, None, "no radio switch");
    assert!(!no_radio.not_seen.iter().any(|n| n == "rfkill"), "{:?}", no_radio.not_seen);
}

/// A tree with every source of the 10 s read; `n` is the value of the throttle counters.
fn laptop(t: &Tree, n: u64) {
    for (file, value) in [("type", "wlan"), ("name", "vendor-wifi"), ("soft", "0"), ("hard", "1")] {
        t.put(&format!("sys/class/rfkill/rfkill0/{file}"), value);
    }
    t.put("sys/class/power_supply/AC/type", "Mains\n");
    t.put("sys/class/power_supply/AC/online", "0\n");
    t.put("sys/class/power_supply/BAT0/type", "Battery\n");
    t.put("sys/class/power_supply/BAT0/status", "Discharging\n");
    t.put("sys/class/power_supply/mouse/type", "Battery\n");
    t.put("sys/class/power_supply/mouse/scope", "Device\n");
    for (cpu, khz, count) in [(0, 800_000, n), (1, 1_200_000, 2 * n)] {
        let dir = format!("sys/devices/system/cpu/cpu{cpu}");
        t.put(&format!("{dir}/cpufreq/scaling_cur_freq"), &format!("{khz}\n"));
        t.put(&format!("{dir}/cpufreq/scaling_max_freq"), "2000000\n");
        t.put(&format!("{dir}/thermal_throttle/core_throttle_count"), &format!("{count}\n"));
        t.put(&format!("{dir}/thermal_throttle/package_throttle_count"), &format!("{n}\n"));
    }
    t.put("sys/class/net/wlo1/operstate", "up\n");
}

#[test]
fn radios_power_and_cpu_are_states_and_the_throttle_counters_are_changes() {
    let t = Tree::new();
    laptop(&t, 5);
    let mut s = Sentinels::new(&t.0, vec!["wlo1".into()]).with_egress(|| None);
    let mut first = RunCounters::default();
    s.add(0, &mut first);
    assert_eq!(first.host.rfkill, Some(vec![RfkillRadio { kind: "wlan".into(), soft: Some(false), hard: Some(true) }]));
    let supply = |kind: &str, online, status: Option<&str>| PowerSupply { kind: kind.into(), online, status: status.map(str::to_string) };
    assert_eq!(first.host.power_supplies, Some(vec![supply("Mains", Some(false), None), supply("Battery", None, Some("Discharging"))]));
    assert_eq!((first.host.cpu_khz, first.host.cpu_max_khz), (Some(1_200_000), Some(2_000_000)));
    assert_eq!((first.host.core_throttles, first.host.package_throttles), (None, None), "the first read");
    assert_eq!((first.host.tunnel_up, first.host.vpn_active), (Some(false), Some(false)), "no tunnel: no need to ask the kernel");
    assert!(first.not_seen.is_empty(), "{:?}", first.not_seen);
    laptop(&t, 8);
    let mut second = RunCounters::default();
    s.add(10, &mut second);
    assert_eq!((second.host.core_throttles, second.host.package_throttles), (Some(6), Some(3)));
}

#[test]
fn a_host_without_the_sources_says_not_seen_and_not_a_value() {
    let t = Tree::new();
    let none = read(&t, &[]);
    assert_eq!(none.host, HostCounters::default());
    let mut not_seen = none.not_seen.clone();
    not_seen.sort();
    assert_eq!(
        not_seen,
        ["core_throttles", "cpu_khz", "cpu_max_khz", "package_throttles", "power_supply", "rfkill", "tunnel_up", "vpn_active"]
    );
}

#[test]
fn a_kernel_that_cannot_say_the_route_leaves_the_vpn_unknown() {
    let t = Tree::new();
    tunnel(&t, "tun0");
    let mut s = Sentinels::new(&t.0, vec!["wlo1".into()]).with_egress(|| None);
    let mut out = RunCounters::default();
    s.add(0, &mut out);
    assert_eq!((out.host.tunnel_up, out.host.vpn_active), (Some(true), None));
    assert!(out.not_seen.iter().any(|n| n == "vpn_active"), "{:?}", out.not_seen);
}

#[test]
fn a_modem_with_a_device_is_not_a_tunnel() {
    let t = Tree::new();
    tunnel(&t, "wwan0");
    std::fs::create_dir_all(t.0.join("sys/class/net/wwan0/device")).unwrap();
    assert_eq!(read(&t, &["wwan0"]).host.vpn_active, Some(false));
}

#[cfg(target_os = "linux")]
#[test]
fn the_kernel_names_the_interface_of_a_route() {
    let to = std::net::IpAddr::from([127, 0, 0, 1]);
    let source = tunnel::source_toward(to).unwrap().expect("a route to the loopback address");
    assert_eq!(sys::owner_of(source).as_deref(), Some("lo"));
}

/// The network card of `iface` on `bus`, with `n` correctable errors. Unix: the bus is a symlink.
#[cfg(unix)]
fn card(t: &Tree, iface: &str, bus: &str, n: u64) {
    let device = t.0.join("sys/class/net").join(iface).join("device");
    t.put(&format!("sys/class/net/{iface}/device/aer_dev_correctable"), &format!("RxErr {n}\nTOTAL_ERR_COR {n}\n"));
    t.put(&format!("sys/class/net/{iface}/device/aer_dev_nonfatal"), "Undefined 0\nTOTAL_ERR_NONFATAL 0\n");
    t.put(&format!("sys/class/net/{iface}/device/aer_dev_fatal"), "Undefined 0\nTOTAL_ERR_FATAL 0\n");
    if std::fs::read_link(device.join("subsystem")).is_err() {
        std::os::unix::fs::symlink(format!("../../bus/{bus}"), device.join("subsystem")).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn pcie_errors_are_read_each_60_s_and_a_usb_adapter_has_none() {
    let t = Tree::new();
    card(&t, "wlo1", "pci", 2);
    card(&t, "usb0", "usb", 2);
    let mut s = Sentinels::new(&t.0, vec!["wlo1".into(), "usb0".into()]).with_egress(|| None);
    let mut read = |secs: u64| {
        let mut out = RunCounters::default();
        s.add(secs * 1_000_000_000, &mut out);
        out
    };
    let errors = |correctable, nonfatal, fatal| Some(vec![PcieErrors { iface: "wlo1".into(), correctable, nonfatal, fatal }]);
    assert_eq!(read(0).host.pcie_errors, errors(None, None, None), "the first read");
    card(&t, "wlo1", "pci", 9);
    assert_eq!(read(50).host.pcie_errors, None, "not due");
    assert_eq!(read(60).host.pcie_errors, errors(Some(7), Some(0), Some(0)));
    std::fs::remove_file(t.0.join("sys/class/net/wlo1/device/aer_dev_fatal")).unwrap();
    let without = read(120);
    assert_eq!(without.host.pcie_errors, errors(Some(0), Some(0), None));
    assert!(without.not_seen.iter().any(|n| n == "wlo1:pcie_errors"), "{:?}", without.not_seen);
    assert!(!without.not_seen.iter().any(|n| n.starts_with("usb0")), "does not apply: {:?}", without.not_seen);
}

/// A supply as sysfs shows it.
fn supply(t: &Tree, name: &str, kind: &str, state: (&str, &str)) {
    t.put(&format!("sys/class/power_supply/{name}/type"), &format!("{kind}\n"));
    t.put(&format!("sys/class/power_supply/{name}/{}", state.0), &format!("{}\n", state.1));
}

fn on_battery(t: &Tree) -> Option<bool> {
    crate::power::read(&t.0).on_battery
}

#[test]
fn power_source_table() {
    // (supplies, on_battery). A missing source is unknown, never "on mains".
    type Row = (&'static [(&'static str, &'static str, (&'static str, &'static str))], Option<bool>);
    let rows: [(&str, Row); 9] = [
        (
            "mains off, battery discharging",
            (&[("AC", "Mains", ("online", "0")), ("BAT0", "Battery", ("status", "Discharging"))], Some(true)),
        ),
        ("mains on, battery charging", (&[("AC", "Mains", ("online", "1")), ("BAT0", "Battery", ("status", "Charging"))], Some(false))),
        ("only mains, on", (&[("AC", "Mains", ("online", "1"))], Some(false))),
        ("only mains, off", (&[("AC", "Mains", ("online", "0"))], Some(true))),
        ("only a full battery", (&[("BAT0", "Battery", ("status", "Full"))], Some(false))),
        (
            "two batteries, one discharges",
            (&[("BAT0", "Battery", ("status", "Full")), ("BAT1", "Battery", ("status", "Discharging"))], Some(true)),
        ),
        (
            "two batteries, none discharges",
            (&[("BAT0", "Battery", ("status", "Charging")), ("BAT1", "Battery", ("status", "Full"))], Some(false)),
        ),
        ("a battery with no status", (&[("BAT0", "Battery", ("capacity", "80"))], None)),
        ("a USB supply only", (&[("ucsi", "USB", ("online", "0"))], None)),
    ];
    for (what, (supplies, want)) in rows {
        let t = Tree::new();
        for (name, kind, state) in supplies {
            supply(&t, name, kind, *state);
        }
        assert_eq!(on_battery(&t), want, "{what}");
    }
}

#[test]
fn no_power_supply_directory_is_unknown_and_a_mouse_battery_is_not_the_host() {
    let t = Tree::new();
    assert_eq!(on_battery(&t), None, "no directory: unknown, not false");
    supply(&t, "mouse", "Battery", ("status", "Discharging"));
    t.put("sys/class/power_supply/mouse/scope", "Device\n");
    assert_eq!(on_battery(&t), None, "the battery of a peripheral says nothing");
    std::fs::create_dir_all(t.0.join("sys/class/power_supply/empty")).unwrap();
    assert_eq!(on_battery(&t), None, "a supply that gives no type is not read as mains");
}

#[test]
fn the_platform_profile_is_read_when_the_file_is_there() {
    let t = Tree::new();
    assert_eq!(crate::power::read(&t.0).profile, None);
    t.put("sys/firmware/acpi/platform_profile", "low-power\n");
    assert_eq!(crate::power::read(&t.0).profile.as_deref(), Some("low-power"));
}

fn vpn(t: &Tree, monitored: &[&str], egress: &'static [&'static str]) -> (Option<bool>, Option<bool>) {
    let monitored: Vec<String> = monitored.iter().map(|m| m.to_string()).collect();
    let r = crate::tunnel::read_with(&t.0, &monitored, &mut || Some(egress.iter().map(|e| e.to_string()).collect()));
    (r.tunnel_up, r.default_route)
}

#[test]
fn vpn_table() {
    let t = Tree::new();
    t.put("sys/class/net/wlo1/operstate", "up\n");
    assert_eq!(vpn(&t, &["wlo1"], &["wlo1"]), (Some(false), Some(false)), "no tunnel");
    tunnel(&t, "tailscale0");
    assert_eq!(vpn(&t, &["wlo1"], &["tailscale0"]), (Some(true), Some(true)), "the default route uses the tunnel");
    assert_eq!(vpn(&t, &["wlo1"], &["wlo1"]), (Some(true), Some(false)), "a split tunnel: up, not the default route");
    let t = Tree::new();
    tunnel(&t, "wg0");
    assert_eq!(vpn(&t, &["wg0"], &["wg0"]), (Some(false), Some(false)), "a monitored wg0 path is a path, not a VPN");
    assert_eq!(vpn(&t, &["wlo1"], &["wg0"]), (Some(true), Some(true)));
}

#[test]
fn an_unreadable_vpn_state_is_unknown() {
    let t = Tree::new();
    let r = crate::tunnel::read_with(&t.0, &[], &mut || Some(vec![]));
    assert_eq!((r.tunnel_up, r.default_route), (None, None), "no sys/class/net");
    tunnel(&t, "tun0");
    let r = crate::tunnel::read_with(&t.0, &[], &mut || None);
    assert_eq!((r.tunnel_up, r.default_route), (Some(true), None), "up, and the kernel cannot tell the route");
}
