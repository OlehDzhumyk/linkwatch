//! The monitored interfaces as the kernel names their devices in the journal: the kernel index,
//! the bus id of the device and its driver, read from sysfs.

use crate::model::IfaceRole;
use std::path::{Path, PathBuf};

/// One monitored interface and the last values read for it. A value that cannot be read now (the
/// device went away) keeps the value read before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Known {
    pub name: String,
    pub role: IfaceRole,
    ifindex: Option<u32>,
    /// `0000:00:14.3` (PCI), `1-2:1.0` (USB interface).
    bus: Option<String>,
    pub driver: Option<String>,
}

pub(super) struct Devices {
    root: PathBuf,
    known: Vec<Known>,
}

impl Devices {
    /// `root` is `/` in use, a fake tree in tests.
    pub(super) fn new(root: &Path, ifaces: &[(String, IfaceRole)]) -> Self {
        let known = ifaces.iter().map(|(name, role)| Known { name: name.clone(), role: *role, ifindex: None, bus: None, driver: None });
        let mut this = Self { root: root.to_path_buf(), known: known.collect() };
        this.refresh();
        this
    }

    /// Reads sysfs again (only when a template matched, so rarely).
    pub(super) fn refresh(&mut self) {
        for k in &mut self.known {
            let dir = self.root.join("sys/class/net").join(&k.name);
            let text = std::fs::read_to_string(dir.join("ifindex")).ok();
            k.ifindex = text.and_then(|t| t.trim().parse().ok()).or(k.ifindex);
            k.bus = link_name(&dir.join("device")).or(k.bus.take());
            k.driver = link_name(&dir.join("device/driver")).or(k.driver.take());
        }
    }

    /// The monitored interface of a `_KERNEL_DEVICE` value or of an interface name of a message.
    pub(super) fn find(&self, device: Option<&str>, name: Option<&str>) -> Option<&Known> {
        let by_device = device.and_then(|d| self.known.iter().find(|k| k.has_device(d)));
        by_device.or_else(|| name.and_then(|n| self.known.iter().find(|k| k.name == n)))
    }
}

impl Known {
    /// `n<ifindex>` is a network interface; `+<subsystem>:<bus id>` a device. A USB port also
    /// names the interfaces of the device on it (`1-2` is the port of `1-2:1.0` and `1-2.1:1.0`).
    fn has_device(&self, device: &str) -> bool {
        if let Some(idx) = device.strip_prefix('n') {
            return idx.parse::<u32>().ok().is_some_and(|i| Some(i) == self.ifindex);
        }
        let Some((_, id)) = device.strip_prefix('+').and_then(|d| d.split_once(':')) else { return false };
        self.bus
            .as_deref()
            .is_some_and(|bus| bus == id || bus.strip_prefix(id).is_some_and(|rest| rest.starts_with(':') || rest.starts_with('.')))
    }
}

fn link_name(path: &Path) -> Option<String> {
    let target = std::fs::read_link(path).ok()?;
    Some(target.file_name()?.to_str()?.to_string())
}
