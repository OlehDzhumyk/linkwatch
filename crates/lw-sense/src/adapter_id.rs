//! Which adapter, driver and kernel measure a path (task 0662): a few small files of sysfs, one of
//! procfs, and one nl80211 question for a radio. No subprocess, no `ioctl`, no permission.
//!
//! | Case | Result |
//! |---|---|
//! | PCI, SDIO or virtio card | its bus; the numbers of the files `device/vendor` and `device/device` |
//! | USB adapter, `device` is a function (it has `bInterfaceNumber`) | bus `usb`; the numbers of the USB device above it. Its serial number and its port are not read |
//! | USB adapter, `device` is the USB device (it has `idVendor`) | bus `usb`; its own numbers, not those of the hub above it. No driver: the kernel names the driver of the whole device there (`usb`), not the one of the radio |
//! | USB adapter, `device` is neither | bus `usb`, no numbers and no driver |
//! | Platform device (the cable port of a small board) | bus `platform`, no numbers |
//! | Interface without a device (bridge, tunnel, loopback) | bus `virtual`, no driver |
//! | Interface that is not there, or another operating system | no entry: the adapter is not known |
//! | The adapter changes while it is read | no entry; the next look reads it |
//! | nl80211 gives no antenna count, or 0 | no count |
//! | The question to nl80211 fails | the entry waits; the next looks ask again, [`ANTENNA_ASKS`] times in all, then no count |
//!
//! In Linux 6.12 these drivers give the USB device itself to the radio (`&udev->dev`): `ath10k_usb`,
//! `ath6kl_usb`, `brcmfmac`, `mwifiex_usb` and `libertas_tf_usb`. The others (`mt76`, `mt7601u`, `rtw88`,
//! `rtl8xxxu`, `ath9k_htc`, ...) give the function.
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

/// How many times one adapter is asked for its antennas when the question fails. A busy driver
/// answers at the next look; one that never answers holds its entry back for two looks only.
const ANTENNA_ASKS: u32 = 3;

/// Reads each path once, and again when its kernel index changes: the driver, the USB device or a
/// person made the interface again. A look can hang in a driver: give each path a clone of its own.
#[derive(Clone)]
pub struct AdapterWatch {
    root: PathBuf,
    index: fn(&Path, &str) -> IfaceIndex,
    antennas: fn(&str) -> anyhow::Result<Option<u32>>,
    seen: Vec<Seen>,
}

/// One path at its last read.
#[derive(Clone)]
struct Seen {
    iface: String,
    index: u32,
    waiting: Option<Waiting>,
}

/// An entry that is complete but for the antennas. It goes out once: a count that comes later must
/// not look like another adapter.
#[derive(Clone)]
struct Waiting {
    entry: AdapterId,
    /// How many questions failed.
    failed: u32,
}

impl AdapterWatch {
    /// `root` is `/` in use, a fake tree in tests.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), index: link::ifindex_in, antennas, seen: Vec::new() }
    }

    /// The adapters of `ifaces` that are new since the last call. One small file for each path when
    /// nothing changed. It can wait for the kernel: use a blocking thread.
    pub fn changed<'a>(&mut self, ifaces: impl IntoIterator<Item = &'a str>) -> Vec<AdapterId> {
        let mut ready = Vec::new();
        for iface in ifaces {
            self.look(iface, &mut ready);
        }
        ready
    }

    /// The entries that still wait for their antennas, without a count: for the end of the watch.
    pub fn unanswered(self) -> Vec<AdapterId> {
        self.seen.into_iter().filter_map(|s| Some(s.waiting?.entry)).collect()
    }

    fn look(&mut self, iface: &str, ready: &mut Vec<AdapterId>) {
        let net = self.root.join("sys/class/net");
        let now = (self.index)(&net, iface).known();
        let seen = self.seen.iter_mut().find(|s| s.iface == iface);
        let same = seen.as_ref().is_some_and(|s| Some(s.index) == now);
        let mut waiting = match seen.and_then(|s| s.waiting.take()) {
            Some(w) if same => w,
            None if same => return,
            old => {
                // That adapter is away: nobody can answer for it now.
                ready.extend(old.map(|w| w.entry));
                if now.is_none() {
                    return;
                }
                Waiting { entry: self.identity(&net.join(iface), iface), failed: 0 }
            }
        };
        let answer = if exists(&net.join(iface).join("phy80211")) { (self.antennas)(iface) } else { Ok(None) };
        let Some(index) = now.filter(|_| (self.index)(&net, iface).known() == now) else {
            // Another adapter got the name during this look: the answer can be of that one, and what
            // was read in this look can be of both. An entry of an earlier look is of one adapter.
            ready.extend(same.then_some(waiting.entry));
            return;
        };
        let waiting = match answer {
            Err(_) if waiting.failed + 1 < ANTENNA_ASKS => Some(Waiting { failed: waiting.failed + 1, ..waiting }),
            answer => {
                waiting.entry.antennas = answer.ok().flatten();
                ready.push(waiting.entry);
                None
            }
        };
        self.seen.retain(|s| s.iface != iface);
        self.seen.push(Seen { iface: iface.to_string(), index, waiting });
    }

    /// The adapter of the interface with the sysfs directory `dir`, which is there. The antennas
    /// are not asked here.
    fn identity(&self, dir: &Path, iface: &str) -> AdapterId {
        let device = dir.join("device");
        let bus = if exists(&device) { link_name(&device.join("subsystem")) } else { Some(AdapterId::VIRTUAL.to_string()) };
        let (numbers, has_driver) = match bus.as_deref() {
            Some("usb") => usb_files(&device),
            _ => (Some(["vendor", "device"]), true),
        };
        let number_in = |file: usize| text(&device.join(numbers?[file])).and_then(|t| number(&t));
        let driver = has_driver.then(|| device.join("driver"));
        AdapterId {
            iface: iface.to_string(),
            since: chrono::Utc::now(),
            kernel: text(&self.root.join("proc/sys/kernel/osrelease")).and_then(plain),
            driver: driver.as_deref().and_then(link_name).and_then(plain),
            driver_version: driver.and_then(|d| text(&d.join("module/version"))).and_then(plain),
            vendor: number_in(0),
            device: number_in(1),
            bus: bus.and_then(plain),
            antennas: None,
        }
    }
}

/// The files with the vendor and the device number of a USB adapter, and whether the driver of
/// `device` is the one of the network interface. The kernel gives `idVendor` to a USB device only and
/// `bInterfaceNumber` to a function only; the directory above a function is always its USB device.
fn usb_files(device: &Path) -> (Option<[&'static str; 2]>, bool) {
    if exists(&device.join("idVendor")) {
        (Some(["idVendor", "idProduct"]), false)
    } else if exists(&device.join("bInterfaceNumber")) {
        (Some(["../idVendor", "../idProduct"]), true)
    } else {
        (None, false)
    }
}

/// One nl80211 session for one question: a question comes only with a new adapter.
fn antennas(iface: &str) -> anyhow::Result<Option<u32>> {
    Nl80211::open()?.antennas(iface)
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
