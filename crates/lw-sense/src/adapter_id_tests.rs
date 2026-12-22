//! Task 0662: each kind of adapter in a fake `/`. Numbers and names are made up or public model
//! numbers; the serial number and the MAC are placeholders that must not come out.

use super::*;

/// A serial number and a MAC in the files next to those that are read.
const SERIAL: &str = "SERIAL0000001";
const MAC: &str = "02:00:00:00:00:01";
/// The place of an adapter on its bus: it must not come out either.
const PORT: &str = "1-2";

struct Tree(tempfile::TempDir);

impl Tree {
    fn new() -> Self {
        let t = Self(tempfile::tempdir().unwrap());
        t.put("proc/sys/kernel/osrelease", "6.8.0-1-test\n");
        t
    }

    fn put(&self, path: &str, text: &str) {
        let p = self.0.path().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn remove(&self, path: &str) {
        std::fs::remove_dir_all(self.0.path().join(path)).unwrap();
    }

    fn iface(&self, name: &str, index: u32) {
        self.put(&format!("sys/class/net/{name}/ifindex"), &format!("{index}\n"));
        self.put(&format!("sys/class/net/{name}/address"), &format!("{MAC}\n"));
    }

    fn watch(&self) -> AdapterWatch {
        AdapterWatch { antennas: |_| Some(2), ..AdapterWatch::new(self.0.path()) }
    }
}

/// Unix: the bus, the driver and the device are symlinks, as in sysfs.
#[cfg(unix)]
impl Tree {
    fn link(&self, path: &str, target: &str) {
        let p = self.0.path().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(self.0.path().join(target), p).unwrap();
    }

    /// The interface `name` on the device `at` (a path below `sys/devices`) of `bus`.
    fn on(&self, name: &str, index: u32, bus: &str, at: &str, driver: &str) {
        self.iface(name, index);
        self.put(&format!("sys/devices/{at}/uevent"), "");
        self.put(&format!("sys/bus/{bus}/drivers/{driver}/bind"), "");
        self.link(&format!("sys/devices/{at}/subsystem"), &format!("sys/bus/{bus}"));
        self.link(&format!("sys/devices/{at}/driver"), &format!("sys/bus/{bus}/drivers/{driver}"));
        self.link(&format!("sys/class/net/{name}/device"), &format!("sys/devices/{at}"));
    }

    fn numbers(&self, at: &str, files: [&str; 2], numbers: [&str; 2]) {
        for (file, n) in files.iter().zip(numbers) {
            self.put(&format!("sys/devices/{at}/{file}"), &format!("{n}\n"));
        }
    }

    /// A USB adapter: the interface is on a function of the USB device, which has the numbers.
    fn usb(&self, name: &str, index: u32, port: &str) {
        self.on(name, index, "usb", &format!("usb1/{port}/{port}:1.0"), "r8152");
        self.numbers(&format!("usb1/{port}"), ["idVendor", "idProduct"], ["0bda", "8153"]);
        self.put(&format!("sys/devices/usb1/{port}/serial"), SERIAL);
    }
}

/// The entry as `meta.json` has it, without the time.
fn stored(a: &AdapterId) -> serde_json::Value {
    let mut v = serde_json::to_value(a).unwrap();
    v.as_object_mut().unwrap().remove("since").expect("each entry has its time");
    v
}

#[cfg(unix)]
#[test]
fn each_kind_of_adapter_gives_what_the_kernel_says_and_no_serial_number_or_mac() {
    let t = Tree::new();
    t.on("wlo1", 2, "pci", "pci0/0000:00:14.3", "iwlwifi");
    t.numbers("pci0/0000:00:14.3", ["vendor", "device"], ["0x8086", "0x2725"]);
    t.put("sys/class/net/wlo1/phy80211/index", "0");
    t.usb("eth1", 3, PORT);
    t.put("sys/bus/usb/drivers/r8152/module/version", "v1.12.13\n");
    t.on("eth0", 4, "platform", "platform/fd580000.ethernet", "bcmgenet");
    t.on("wlan0", 5, "sdio", "mmc1/mmc1:0001:1", "brcmfmac");
    t.numbers("mmc1/mmc1:0001:1", ["vendor", "device"], ["0x02d0", "0xa9a6"]);
    t.iface("br0", 6);
    // An empty file is not read: no empty version.
    t.put("sys/bus/platform/drivers/bcmgenet/module/version", "\n");

    let kernel = "6.8.0-1-test";
    let rows = [
        serde_json::json!({"iface": "wlo1", "kernel": kernel, "driver": "iwlwifi", "bus": "pci", "vendor": "8086", "device": "2725", "antennas": 2}),
        serde_json::json!({"iface": "eth1", "kernel": kernel, "driver": "r8152", "driver_version": "v1.12.13", "bus": "usb", "vendor": "0bda", "device": "8153"}),
        serde_json::json!({"iface": "eth0", "kernel": kernel, "driver": "bcmgenet", "bus": "platform"}),
        serde_json::json!({"iface": "wlan0", "kernel": kernel, "driver": "brcmfmac", "bus": "sdio", "vendor": "02d0", "device": "a9a6"}),
        serde_json::json!({"iface": "br0", "kernel": kernel, "bus": "virtual"}),
    ];
    let found = t.watch().changed(["wlo1", "eth1", "eth0", "wlan0", "br0", "gone0"]);
    let found: Vec<_> = found.iter().map(stored).collect();
    assert_eq!(found, rows, "an interface that is not there has no entry");
    let all = serde_json::to_string(&found).unwrap();
    for private in [SERIAL, MAC, PORT, "0000:00:14.3", "mmc1"] {
        assert!(!all.contains(private), "{private} in {all}");
    }
}

/// Two adapters of one model give equal values: only `host_id` or the path tells them apart.
#[cfg(unix)]
#[test]
fn two_adapters_of_one_model_differ_only_in_the_name_of_the_path() {
    let t = Tree::new();
    t.usb("eth1", 3, "1-2");
    t.usb("eth2", 4, "1-3");
    let [a, b] = &t.watch().changed(["eth1", "eth2"])[..] else { panic!("two entries") };
    assert!(!a.same_values(b));
    assert!(a.same_values(&AdapterId { iface: "eth1".into(), ..b.clone() }));
}

/// A radio whose driver gives no antenna count: no count, and the rest stays.
#[test]
fn a_radio_without_an_antenna_count_has_no_count() {
    let t = Tree::new();
    t.iface("wlan0", 2);
    t.put("sys/class/net/wlan0/phy80211/index", "0");
    let mut watch = AdapterWatch { antennas: |_| None, ..t.watch() };
    let found = watch.changed(["wlan0"]);
    let want = serde_json::json!({"iface": "wlan0", "kernel": "6.8.0-1-test", "bus": "virtual"});
    assert_eq!(found.iter().map(stored).collect::<Vec<_>>(), [want]);
}

/// Hot plug: an adapter that comes later is read then; another one under the same name is read
/// again; an unchanged one, or one that is away, is not.
#[test]
fn an_adapter_is_read_once_and_again_when_its_index_changes() {
    let t = Tree::new();
    t.iface("eth0", 2);
    let mut watch = t.watch();
    let mut names = || watch.changed(["eth0", "eth1"]).into_iter().map(|a| a.iface).collect::<Vec<_>>();
    assert_eq!(names(), ["eth0"]);
    assert_eq!(names(), [""; 0], "nothing changed");
    t.iface("eth1", 3);
    assert_eq!(names(), ["eth1"], "it came after the start");
    t.remove("sys/class/net/eth1");
    assert_eq!(names(), [""; 0], "away");
    t.iface("eth1", 9);
    assert_eq!(names(), ["eth1"], "it came back: it can be another one");
}

/// The adapter goes, or another one gets its name, between two files: the values can be of both, so
/// they are not kept, and the next look reads the adapter that is there.
#[test]
fn a_change_during_the_read_gives_no_entry() {
    let t = Tree::new();
    t.iface("eth0", 2);
    let mut watch = AdapterWatch { index: changing_index, ..t.watch() };
    assert_eq!(watch.changed(["eth0"]), []);
    assert_eq!(watch.changed(["eth0"]).len(), 1);
}

/// The index 2 at the first question of a thread, 3 at each later one.
fn changing_index(_: &Path, _: &str) -> IfaceIndex {
    thread_local!(static ASKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    IfaceIndex::Known(if ASKED.replace(true) { 3 } else { 2 })
}

/// A system whose interfaces are not read: no entry, so the adapter is not known.
#[test]
fn an_index_that_cannot_be_read_gives_no_entry() {
    let t = Tree::new();
    t.iface("eth0", 2);
    let mut watch = AdapterWatch { index: |_, _| IfaceIndex::Unreadable, ..t.watch() };
    assert_eq!(watch.changed(["eth0"]), []);
}

#[test]
fn a_number_has_one_form_and_a_long_or_empty_text_is_not_read() {
    let numbers = [("0x8086", Some("8086")), ("0BDA", Some("0bda")), ("0x1", Some("0001")), ("", None), ("0x12345", None), ("n/a", None)];
    for (text, want) in numbers {
        assert_eq!(number(text).as_deref(), want, "{text:?}");
    }
    for (text, kept) in [("1.2", true), ("", false), ("a\nb", false), (&*"x".repeat(TEXT_MAX + 1), false)] {
        assert_eq!(plain(text.to_string()).is_some(), kept, "{text:?}");
    }
}
