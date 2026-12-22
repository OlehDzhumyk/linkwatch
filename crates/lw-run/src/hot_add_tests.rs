//! Task 0434: the rescan on a fake `/sys/class/net` and a fake clock. One row of the state table
//! (task file) per step.

use super::*;
use std::path::Path;

/// A physical interface under the fake sysfs `root`: a `device` link and ARPHRD_ETHER.
fn plug(root: &Path, name: &str, wifi: bool) {
    let dir = root.join(name);
    std::fs::create_dir_all(dir.join("device")).unwrap();
    std::fs::write(dir.join("type"), "1\n").unwrap();
    if wifi {
        std::fs::create_dir_all(dir.join("wireless")).unwrap();
    }
}

fn unplug(root: &Path, name: &str) {
    std::fs::remove_dir_all(root.join(name)).unwrap();
}

fn names(list: &IfaceList) -> Vec<(String, IfaceRole)> {
    list.get().to_vec()
}

/// The rescan on a fake clock: one step is one rescan (10 s).
struct Rig {
    root: tempfile::TempDir,
    list: IfaceList,
    seen: Vec<String>,
}

impl Rig {
    fn new() -> Self {
        Self { root: tempfile::tempdir().unwrap(), list: IfaceList::default(), seen: Vec::new() }
    }

    fn step(&mut self) {
        let seen = &mut self.seen;
        rescan(self.root.path(), &self.list, &mut |ev| {
            let EventKind::LinkChange { iface, from, .. } = ev else { panic!("{ev:?}") };
            assert!(!from.present, "from: not present");
            seen.push(iface);
        });
    }
}

#[test]
fn the_rescan_adds_each_new_physical_interface_once() {
    let mut r = Rig::new();
    let root = r.root.path().to_path_buf();
    // Zero paths at start; nothing for 30 s (three rescans).
    (0..3).for_each(|_| r.step());
    assert!(names(&r.list).is_empty() && r.seen.is_empty());
    // The only adapter, 30 s after the start: a path at the next rescan, one event.
    plug(&root, "eth1", false);
    r.step();
    assert_eq!(names(&r.list), [("eth1".into(), IfaceRole::Ethernet)]);
    assert_eq!(r.seen, ["eth1"]);
    // It goes away and comes back: still one path, no second event.
    unplug(&root, "eth1");
    r.step();
    plug(&root, "eth1", false);
    r.step();
    assert_eq!((names(&r.list).len(), r.seen.len()), (1, 1));
    // Two in the same rescan: both, sorted by name, with their roles.
    plug(&root, "wlan1", true);
    plug(&root, "eth2", false);
    r.step();
    let want: Vec<(String, IfaceRole)> =
        vec![("eth1".into(), IfaceRole::Ethernet), ("eth2".into(), IfaceRole::Ethernet), ("wlan1".into(), IfaceRole::Wifi)];
    assert_eq!(names(&r.list), want);
    assert_eq!(r.seen, ["eth1", "eth2", "wlan1"]);
    // Virtual interfaces never become a path, also with a `device` link.
    for v in ["lo", "docker0", "veth12", "br-lan", "virbr0", "tun0", "wg0"] {
        plug(&root, v, false);
    }
    r.step();
    assert_eq!(names(&r.list).len(), 3, "{:?}", names(&r.list));
    // A rename (E6): the new name is a new path, the old one stays.
    unplug(&root, "eth2");
    plug(&root, "enx0a", false);
    r.step();
    assert_eq!(r.seen, ["eth1", "eth2", "wlan1", "enx0a"]);
    assert!(names(&r.list).iter().any(|(n, _)| n == "eth2"));
}

/// The rescan task ends at the stop request, also in the middle of its wait.
#[tokio::test]
async fn the_rescan_task_stops_at_the_stop_request() {
    let root = tempfile::tempdir().unwrap();
    let sys = SysNet { root: root.path().to_path_buf(), rescan: Duration::from_secs(10) };
    let (stop, mut rx) = watch::channel(false);
    let task = tokio::spawn(async move { rescan_until_stop(&sys, &IfaceList::default(), &mut rx, |_| {}).await });
    tokio::task::yield_now().await;
    stop.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(1), task).await.expect("the rescan stops").unwrap();
}

/// Hard case: two sources (a link-new event and a rescan) give the same interface. The list never
/// holds a name twice, also when one batch repeats it.
#[test]
fn a_name_is_added_once() {
    let list = IfaceList::new(vec![("eth1".into(), IfaceRole::Ethernet)]);
    let found = vec![("eth1".into(), IfaceRole::Ethernet), ("wlan1".into(), IfaceRole::Wifi), ("wlan1".into(), IfaceRole::Wifi)];
    assert_eq!(list.add_new(found.clone()), [("wlan1".into(), IfaceRole::Wifi)]);
    assert!(list.add_new(found).is_empty());
    assert_eq!(list.get().len(), 2);
}

/// A USB NIC under the fake sysfs `root` with a driver link (task 0471). Unix: a symlink.
#[cfg(unix)]
fn plug_usb(root: &Path, name: &str, driver: &str) {
    plug(root, name, false);
    let link = root.join(name).join("device/driver");
    std::os::unix::fs::symlink(format!("../../../bus/usb/drivers/{driver}"), link).unwrap();
}

/// Task 0471: a tethering link that appears later is not a path, a dongle is; no event for it.
#[cfg(unix)]
#[test]
fn the_rescan_skips_usb_tethering_and_adds_a_dongle() {
    let mut r = Rig::new();
    let root = r.root.path().to_path_buf();
    plug_usb(&root, "usb0", "rndis_host");
    plug_usb(&root, "eth1", "ipheth");
    r.step();
    assert!(names(&r.list).is_empty() && r.seen.is_empty(), "{:?}", names(&r.list));
    plug_usb(&root, "enx0a", "r8152");
    r.step();
    assert_eq!(names(&r.list), [("enx0a".into(), IfaceRole::Ethernet)]);
    assert_eq!(r.seen, ["enx0a"]);
}

/// Task 0471: an interface named in the config is measured, also a tethering link (auto mode off).
#[cfg(target_os = "linux")]
#[test]
fn a_configured_tethering_link_is_still_a_path() {
    let root = tempfile::tempdir().unwrap();
    plug_usb(root.path(), "usb0", "rndis_host");
    let iface = config::IfaceConfig { name: "usb0".into(), role: Some(IfaceRole::Ethernet) };
    let cfg = Config { interfaces: vec![iface], ..Default::default() };
    assert_eq!(find_ifaces_in(&cfg, root.path()).unwrap().paths, [("usb0".into(), IfaceRole::Ethernet)]);
    let auto = Config { interfaces: Vec::new(), ..Default::default() };
    assert_eq!(find_ifaces_in(&auto, root.path()).unwrap_or_default(), Candidates::default(), "auto mode must skip it");
}

/// Review 0462 r1 f2: under `ipv6 = "off"` the `link_change` of a new path stores no IPv6 part.
#[test]
fn a_link_change_under_ipv6_off_has_no_ipv6_part() {
    let v6 = Link6 { ipv6: Some("2001:db8::10".parse().unwrap()), ipv6_dad_failed: true, gateway6: Some("fe80::1".parse().unwrap()) };
    let to = LinkState { present: true, v6, ..LinkState::default() };
    let ev = without_v6(EventKind::LinkChange { iface: "eth1".into(), from: to.clone(), to });
    let EventKind::LinkChange { from, to, .. } = ev else { panic!("{ev:?}") };
    assert_eq!((from.v6, to.v6, to.present), (Link6::default(), Link6::default(), true));
}

/// Task 0627: an interface without a role is no path, and one note names it: not one for each
/// rescan, and not a second one after the note of the session start.
#[test]
fn an_interface_without_a_role_gets_one_note_and_no_path() {
    use IfaceRole::{Ethernet, Wifi};
    let found = |paths: &[(&str, IfaceRole)], no_role: &[&str]| {
        let paths = paths.iter().map(|(n, r)| (n.to_string(), *r)).collect();
        Some(Candidates { paths, no_role: no_role.iter().map(|n| n.to_string()).collect() })
    };
    let list = IfaceList::from(found(&[("net0", Ethernet)], &["net1"]));
    assert_eq!((names(&list), list.notes()), (vec![("net0".into(), Ethernet)], vec![no_role_note("net1")]));
    let rescan = |found: Option<Candidates>| {
        let mut out = Vec::new();
        take(found, &list, &mut |ev| match ev {
            EventKind::Note { text } => out.push(text),
            EventKind::LinkChange { iface, .. } => out.push(iface),
            ev => panic!("{ev:?}"),
        });
        out
    };
    let steps = [
        ("the start had its note", found(&[("net0", Ethernet)], &["net1"]), vec![]),
        ("a new one", found(&[("net0", Ethernet)], &["net1", "net2"]), vec![no_role_note("net2")]),
        ("the same", found(&[("net0", Ethernet)], &["net1", "net2"]), vec![]),
        ("a read that failed", None, vec![]),
        ("the role of a path is not readable now", found(&[], &["net0", "net1", "net2"]), vec![]),
        ("the role is readable now", found(&[("net0", Ethernet), ("net2", Wifi)], &["net1"]), vec!["net2".to_string()]),
    ];
    for (case, found, want) in steps {
        assert_eq!(rescan(found), want, "{case}");
    }
    assert_eq!(names(&list), [("net0".into(), Ethernet), ("net2".into(), Wifi)]);
    assert_eq!(list.notes(), [no_role_note("net1")], "the next session names only the one that is still not measured");
}

/// Task 0627: a role in the config helps only where the link can be read. Without the link, a
/// configured interface is "not present" in each tick: a false outage.
#[test]
fn the_advice_to_give_a_role_needs_a_readable_link() {
    assert!(no_role_text("net1", true).contains("set its role under [[interfaces]]"));
    let unread = [no_role_text("net1", false), LIST_UNREAD.to_string()];
    assert!(unread.iter().all(|t| !t.contains("[[interfaces]]")), "{unread:?}");
    assert_eq!(LIST_UNREAD.contains("make /sys/class/net readable"), cfg!(target_os = "linux"), "{LIST_UNREAD}");
}

/// Task 0627: "there is none yet" is a note only when the interfaces were read.
#[test]
fn a_run_that_cannot_read_the_interfaces_does_not_say_that_there_is_none() {
    let list = IfaceList::from(None);
    assert_eq!(list.notes(), [LIST_UNREAD]);
    take(None, &list, &mut |ev| panic!("{ev:?}"));
    assert_eq!(list.notes(), [LIST_UNREAD], "still not read");
    take(Some(Candidates::default()), &list, &mut |ev| panic!("{ev:?}"));
    assert_eq!(list.notes(), [WAITING], "read now, and there is none");
    // Control: a read list with a path needs no note.
    assert!(IfaceList::new(vec![("net0".into(), IfaceRole::Ethernet)]).notes().is_empty());
}
