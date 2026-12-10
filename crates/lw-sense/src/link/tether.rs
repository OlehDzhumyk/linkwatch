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

/// Name of the kernel driver behind `iface` (the last part of the `device/driver` link), if any.
fn driver_of(iface_dir: &Path) -> Option<String> {
    let link = std::fs::read_link(iface_dir.join("device/driver")).ok()?;
    link.file_name().map(|s| s.to_string_lossy().into_owned())
}

/// True if `iface` (under the sysfs directory `root`) is a USB tethering link. No driver link
/// means unknown, so not a tether. Logs one info line per interface name and process.
pub(super) fn is_usb_tether(root: &Path, iface: &str) -> bool {
    let Some(driver) = driver_of(&root.join(iface)) else { return false };
    if !TETHER_DRIVERS.contains(&driver.as_str()) {
        return false;
    }
    if TOLD.lock().unwrap_or_else(|e| e.into_inner()).insert(iface.to_string()) {
        tracing::info!(%iface, %driver, "{iface}: USB tethering, not measured; list it under [[interfaces]] to measure it");
    }
    true
}

#[cfg(test)]
mod tests {
    use crate::link::list_candidates_in;
    use std::path::Path;

    /// A NIC under the fake sysfs `root`: a `device` dir, ARPHRD_ETHER, and the driver link the
    /// kernel makes (`device/driver` -> `.../drivers/<name>`); `None` = no driver link.
    fn nic(root: &Path, name: &str, driver: Option<&str>) {
        let dev = root.join(name).join("device");
        std::fs::create_dir_all(&dev).unwrap();
        std::fs::write(root.join(name).join("type"), "1\n").unwrap();
        if let Some(d) = driver {
            std::os::unix::fs::symlink(format!("../../../bus/usb/drivers/{d}"), dev.join("driver")).unwrap();
        }
    }

    fn names(root: &Path) -> Vec<String> {
        list_candidates_in(root).into_iter().map(|(n, _)| n).collect()
    }

    /// State table (task 0471): the sysfs driver decides, not the name.
    #[test]
    fn usb_tethering_links_are_not_candidates() {
        // (name, driver, kept, why)
        let rows = [
            ("usb0", Some("rndis_host"), false, "Android RNDIS tethering"),
            ("eth1", Some("ipheth"), false, "iPhone tethering, a name that looks like a NIC"),
            ("usb1", Some("cdc_ether"), false, "CDC ether gadget link"),
            ("enp0s20u1", Some("cdc_ncm"), false, "CDC NCM gadget link"),
            ("enxa0b1c2", Some("r8152"), true, "USB Ethernet dongle"),
            ("usb0", Some("r8152"), true, "a usb* name with a dongle driver"),
            ("eth2", Some("ax88179_178a"), true, "USB 3 Ethernet dongle"),
            ("eth3", Some("asix"), true, "USB 2 Ethernet dongle"),
            ("eth0", Some("e1000e"), true, "PCI Ethernet"),
            ("usb2", None, true, "no driver link: unknown, measured"),
            ("wwan0", Some("qmi_wwan"), true, "a modem, not tethering"),
        ];
        for (name, driver, kept, why) in rows {
            let root = std::env::temp_dir().join(format!("lw-sense-tether-{}", uuid::Uuid::new_v4()));
            nic(&root, name, driver);
            let want: Vec<String> = if kept { vec![name.to_string()] } else { Vec::new() };
            assert_eq!(names(&root), want, "{name} {driver:?}: {why}");
            std::fs::remove_dir_all(&root).unwrap();
        }
    }
}
