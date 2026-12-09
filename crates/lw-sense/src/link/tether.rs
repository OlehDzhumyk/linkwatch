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
