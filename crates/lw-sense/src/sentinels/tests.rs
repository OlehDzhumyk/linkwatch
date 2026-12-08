use super::*;
use crate::model::{EventKind, HostAlertKind, UeventAction, UeventEvent, UeventSubsystem};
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
    assert_eq!((*alert, iface.as_deref(), *cause), (HostAlertKind::DriverReset, Some("wlo1"), None));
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
fn a_veth_pair_is_dropped_and_a_name_made_from_a_mac_keeps_only_its_prefix() {
    let got = events(vec![
        uevent("add", "net", &["INTERFACE=veth1a2b3c"]),
        uevent("add", "net", &["INTERFACE=enx020000000001"]),
        uevent("change", "net", &["INTERFACE=eth7"]),
        uevent("remove", "block", &[]),
    ]);
    assert_eq!(stored(&got).iter().map(|u| u.iface.as_deref()).collect::<Vec<_>>(), [Some("enx")]);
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
