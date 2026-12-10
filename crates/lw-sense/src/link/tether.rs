//! USB phone tethering (task 0471): such a link is no path in auto mode and hot-add.
//!
//! The kernel driver decides (`device/driver` link name), never the interface name: a USB
//! Ethernet dongle can be called `usb0`, and a phone can be called `eth1`. An interface named in
//! the config never comes here (`lw-run` `resolve_ifaces`), so the owner can still measure one.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

/// Drivers of a phone that shares its mobile data over USB: Android RNDIS (`rndis_host`), iPhone
/// (`ipheth`), and the CDC gadget links (`cdc_ether`, `cdc_ncm`). A USB dongle or dock with its own
/// chip (`r8152`, `ax88179_178a`, `asix`) is not here: it is a real Ethernet path. A dock that
/// shows up as `cdc_ncm` is skipped too: the log line tells how to list it; a tether measured as a
/// home path would be the worse mistake (owner 2026-12-09).
const TETHER_DRIVERS: [&str; 4] = ["rndis_host", "ipheth", "cdc_ether", "cdc_ncm"];

/// The interfaces already named in an info line: the rescan runs every 10 s, the line comes once.
static TOLD: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

/// A tethering link that auto mode does not measure (task 0473): `linkwatch check` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedTether {
    pub iface: String,
    /// The kernel driver that made it a tethering link.
    pub driver: String,
}

/// Name of the kernel driver behind `iface` (the last part of the `device/driver` link), if any.
fn driver_of(iface_dir: &Path) -> Option<String> {
    let link = std::fs::read_link(iface_dir.join("device/driver")).ok()?;
    link.file_name().map(|s| s.to_string_lossy().into_owned())
}

/// The driver of `iface` (under the sysfs directory `root`) when it is a USB tethering link; None
/// when it is a path. No driver link means unknown, so not a tether.
fn tether_driver(root: &Path, iface: &str) -> Option<String> {
    let driver = driver_of(&root.join(iface))?;
    TETHER_DRIVERS.contains(&driver.as_str()).then_some(driver)
}

/// True if `iface` (under the sysfs directory `root`) is a USB tethering link. Logs one info line
/// per interface name and process.
pub(super) fn is_usb_tether(root: &Path, iface: &str) -> bool {
    let Some(driver) = tether_driver(root, iface) else { return false };
    if TOLD.lock().unwrap_or_else(|e| e.into_inner()).insert(iface.to_string()) {
        tracing::info!(%iface, %driver, "{iface}: USB tethering, not measured; list it under [[interfaces]] to measure it");
    }
    true
}

/// The tethering links that [`super::list_candidates`] leaves out, sorted by name. No log line.
pub fn skipped_tethers() -> Vec<SkippedTether> {
    skipped_tethers_in(Path::new(super::SYS_NET))
}

/// [`skipped_tethers`] under the sysfs directory `root` (a fake one in tests).
pub fn skipped_tethers_in(root: &Path) -> Vec<SkippedTether> {
    super::physical_names(root)
        .into_iter()
        .filter_map(|iface| tether_driver(root, &iface).map(|driver| SkippedTether { iface, driver }))
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::link::{list_candidates_in, skipped_tethers_in};
    use std::path::Path;

    /// A MAC with a vendor OUI (globally administered: bit 0x02 of the first octet clear).
    const VENDOR: Option<&str> = Some("00:e0:4c:68:00:01");
    /// A random MAC (locally administered: bit 0x02 of the first octet set), as a phone gadget has.
    const LOCAL: Option<&str> = Some("da:4f:1e:00:00:02");

    /// A NIC under the fake sysfs `root`: a `device` dir, ARPHRD_ETHER, the driver link the kernel
    /// makes (`device/driver` -> `.../drivers/<name>`; `None` = no driver link), and the `address`
    /// file (`None` = no file).
    fn nic(root: &Path, name: &str, driver: Option<&str>, mac: Option<&str>) {
        let dev = root.join(name).join("device");
        std::fs::create_dir_all(&dev).unwrap();
        std::fs::write(root.join(name).join("type"), "1\n").unwrap();
        if let Some(d) = driver {
            std::os::unix::fs::symlink(format!("../../../bus/usb/drivers/{d}"), dev.join("driver")).unwrap();
        }
        if let Some(m) = mac {
            std::fs::write(root.join(name).join("address"), format!("{m}\n")).unwrap();
        }
    }

    fn names(root: &Path) -> Vec<String> {
        list_candidates_in(root).into_iter().map(|(n, _)| n).collect()
    }

    fn skipped(root: &Path) -> Vec<(String, String)> {
        skipped_tethers_in(root).into_iter().map(|s| (s.iface, s.driver)).collect()
    }

    /// State table (tasks 0471, 0473): the sysfs driver decides, not the name; for the CDC drivers
    /// the MAC decides too. A skipped link is in the skipped list with its driver.
    #[test]
    fn usb_tethering_links_are_not_candidates() {
        // (name, driver, mac, kept, why)
        let rows = [
            ("usb0", Some("rndis_host"), LOCAL, false, "Android RNDIS tethering"),
            ("usb0", Some("rndis_host"), VENDOR, false, "RNDIS is skipped by driver, also with a vendor MAC"),
            ("eth1", Some("ipheth"), VENDOR, false, "iPhone tethering, a name that looks like a NIC"),
            ("usb1", Some("cdc_ether"), LOCAL, false, "CDC ether gadget link with a random local MAC"),
            ("enp0s20u1", Some("cdc_ncm"), LOCAL, false, "a cdc_ncm phone with a random local MAC"),
            ("enp0s20u2", Some("cdc_ncm"), None, false, "cdc_ncm with no address read: the phone side"),
            ("enx00e04c6", Some("cdc_ncm"), VENDOR, true, "RTL8156 adapter on cdc_ncm, vendor OUI"),
            ("enx00e04c7", Some("cdc_ether"), VENDOR, true, "RTL8153 dock on cdc_ether, vendor OUI"),
            ("enxa0b1c2", Some("r8152"), LOCAL, true, "USB Ethernet dongle, a set local MAC"),
            ("usb0", Some("r8152"), VENDOR, true, "a usb* name with a dongle driver"),
            ("eth2", Some("ax88179_178a"), VENDOR, true, "USB 3 Ethernet dongle"),
            ("eth3", Some("asix"), VENDOR, true, "USB 2 Ethernet dongle"),
            ("eth0", Some("e1000e"), VENDOR, true, "PCI Ethernet"),
            ("usb2", None, LOCAL, true, "no driver link: unknown, measured"),
            ("wwan0", Some("qmi_wwan"), LOCAL, true, "a modem, not tethering"),
        ];
        for (name, driver, mac, kept, why) in rows {
            let root = std::env::temp_dir().join(format!("lw-sense-tether-{}", uuid::Uuid::new_v4()));
            nic(&root, name, driver, mac);
            let (want, want_skipped) = if kept {
                (vec![name.to_string()], Vec::new())
            } else {
                (Vec::new(), vec![(name.to_string(), driver.expect("a skipped row has a driver").to_string())])
            };
            assert_eq!(names(&root), want, "{name} {driver:?} {mac:?}: {why}");
            assert_eq!(skipped(&root), want_skipped, "{name} {driver:?} {mac:?}: {why}");
            std::fs::remove_dir_all(&root).unwrap();
        }
    }
}
