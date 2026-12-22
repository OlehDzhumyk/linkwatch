//! Which adapter, driver and kernel measure a path (task 0662): a few small files of sysfs, one of
//! procfs, and one nl80211 question for a radio. No subprocess, no `ioctl`, no permission.
//!
//! | Case | Result |
//! |---|---|
//! | PCI, SDIO or virtio card | its bus; the numbers of the files `device/vendor` and `device/device` |
//! | USB adapter | bus `usb`; the numbers of the USB device above the interface. Its serial number and its port are not read |
//! | Platform device (the cable port of a small board) | bus `platform`, no numbers |
//! | Interface without a device (bridge, tunnel, loopback) | bus `virtual`, no driver |
//! | Interface that is not there, or another operating system | no entry: the adapter is not known |
//! | The adapter changes while it is read | no entry; the next look reads it |
//! | nl80211 gives no antenna count, or 0 | no count |
//!
//! The firmware version is not here: the kernel gives it only to the `ethtool` `ioctl`. The files
//! read here are stored values of the kernel; none of them asks the device.

use crate::link::{self, IfaceIndex};
use crate::model::AdapterId;
use crate::sentinels::{exists, link_name, text};
use crate::wifi::Nl80211;
use std::path::{Path, PathBuf};

/// The longest text that is stored. A longer one is no name and no version.
const TEXT_MAX: usize = 64;

/// Reads each path once, and again when its kernel index changes: the driver, the USB device or a
/// person made the interface again.
pub struct AdapterWatch {
    root: PathBuf,
    index: fn(&Path, &str) -> IfaceIndex,
    antennas: fn(&str) -> Option<u32>,
    /// The index of each path at its last read.
    read: Vec<(String, u32)>,
}

impl AdapterWatch {
    /// `root` is `/` in use, a fake tree in tests.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), index: link::ifindex_in, antennas, read: Vec::new() }
    }

    /// The adapters of `ifaces` that are new since the last call. One small file for each path when
    /// nothing changed. It can wait for the kernel: use a blocking thread.
    pub fn changed<'a>(&mut self, ifaces: impl IntoIterator<Item = &'a str>) -> Vec<AdapterId> {
        ifaces.into_iter().filter_map(|i| self.changed_one(i)).collect()
    }

    fn changed_one(&mut self, iface: &str) -> Option<AdapterId> {
        let net = self.root.join("sys/class/net");
        let now = (self.index)(&net, iface).known()?;
        if self.read.iter().any(|(name, idx)| name == iface && *idx == now) {
            return None;
        }
        let found = self.identity(&net.join(iface), iface);
        // Another adapter got the name during the read: the values can be of both.
        if (self.index)(&net, iface).known() != Some(now) {
            return None;
        }
        self.read.retain(|(name, _)| name != iface);
        self.read.push((iface.to_string(), now));
        Some(found)
    }

    /// The adapter of the interface with the sysfs directory `dir`, which is there.
    fn identity(&self, dir: &Path, iface: &str) -> AdapterId {
        let device = dir.join("device");
        let bus = if exists(&device) { link_name(&device.join("subsystem")) } else { Some(AdapterId::VIRTUAL.to_string()) };
        // The device of a USB network interface is one function of the USB device above it.
        let (vendor, model) = if bus.as_deref() == Some("usb") { ("../idVendor", "../idProduct") } else { ("vendor", "device") };
        AdapterId {
            iface: iface.to_string(),
            since: chrono::Utc::now(),
            kernel: text(&self.root.join("proc/sys/kernel/osrelease")).and_then(plain),
            driver: link_name(&device.join("driver")).and_then(plain),
            driver_version: text(&device.join("driver/module/version")).and_then(plain),
            vendor: text(&device.join(vendor)).and_then(|t| number(&t)),
            device: text(&device.join(model)).and_then(|t| number(&t)),
            bus: bus.and_then(plain),
            antennas: exists(&dir.join("phy80211")).then(|| (self.antennas)(iface)).flatten(),
        }
    }
}

/// One nl80211 session for one question: a question comes only with a new adapter.
fn antennas(iface: &str) -> Option<u32> {
    Nl80211::open().ok()?.antennas(iface).ok().flatten()
}

/// A name or a version as the kernel gives it. An empty text is not read, not an empty name.
fn plain(t: String) -> Option<String> {
    (!t.is_empty() && t.len() <= TEXT_MAX && t.bytes().all(|b| b == b' ' || b.is_ascii_graphic())).then_some(t)
}

/// A vendor or device number in one form: sysfs has `0x8086` for PCI and `0bda` for USB.
fn number(t: &str) -> Option<String> {
    u16::from_str_radix(t.trim_start_matches("0x"), 16).ok().map(|n| format!("{n:04x}"))
}

#[cfg(test)]
#[path = "adapter_id_tests.rs"]
mod tests;
