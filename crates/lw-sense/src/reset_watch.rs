//! Wi-Fi driver or firmware restarts that keep the network interface (task 0220, H2). A reset
//! that makes a new interface index is `link::IfindexWatch`; this watch sees the others.
//!
//! | Signal | Strength | Event |
//! |---|---|---|
//! | a new `/sys/class/devcoredump/devcdN` whose `failing_device` is the device of the interface | strong | `driver_reset` (detail `devcoredump`) |
//! | `carrier_changes` grew, the station connected time went back to near 0, the same BSSID, no AP disconnect, timeout or roam in the 15 s before | weak | `driver_reset_soft` |
//! | `statistics/rx_packets` went back | weak | `driver_reset_soft` |
//!
//! Limits: a dump exists only when the driver supports `devcoredump` and the kernel has
//! `CONFIG_DEV_COREDUMP`; the kernel removes a dump after 5 minutes, so a reset between two reads
//! more than 5 minutes apart is not seen. An AP disconnect in the 15 s after a soft sign is not
//! checked here: the analyzer must check it. Needs no capability: sysfs reads only.

use crate::link::read_u64;
use crate::model::{EventKind, HostAlertKind, WifiStation};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "reset_watch/sys_other.rs"]
mod sys;

pub mod limits {
    /// A station connected time at or below this (s) after the carrier changed: the station
    /// associated again just now. A poll every 1 to 5 s sees a new association at 0 to 5 s.
    pub const SOFT_CONNECTED_MAX_S: u32 = 10;
    /// An AP disconnect, a timeout or a roam in this time (s) before a soft sign explains it: it
    /// is a reconnect, not a reset (task 0220).
    pub const MLME_EXPLAINS_S: i64 = 15;
}

/// What the watch reads for one Wi-Fi interface in one round.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IfaceRead {
    pub carrier_changes: Option<u64>,
    pub rx_packets: Option<u64>,
    pub bssid: Option<String>,
    pub connected_s: Option<u32>,
}

/// The state of the watch between rounds: the dumps seen and the last read of each interface.
#[derive(Debug)]
pub struct ResetWatch {
    /// The sysfs root: `/sys`, a fake tree in tests.
    sys: PathBuf,
    /// The dump names seen. `None` before the first listing: dumps from before the run are old.
    dumps: Option<HashSet<OsString>>,
    prev: HashMap<String, IfaceRead>,
}

impl ResetWatch {
    pub fn system() -> Self {
        Self::under(Path::new("/sys"))
    }

    pub fn under(sys: &Path) -> Self {
        Self { sys: sys.to_path_buf(), dumps: None, prev: HashMap::new() }
    }

    /// Reads the sysfs counters of `iface` and takes the BSSID and connected time of `station`.
    pub fn read(&self, iface: &str, station: Option<&WifiStation>) -> IfaceRead {
        let base = self.sys.join("class/net").join(iface);
        let st = station.filter(|s| s.connected);
        IfaceRead {
            carrier_changes: read_u64(&base.join("carrier_changes")),
            rx_packets: read_u64(&base.join("statistics/rx_packets")),
            bssid: st.and_then(|s| s.bssid.clone()),
            connected_s: st.and_then(|s| s.connected_s),
        }
    }

    /// New crash dumps of the devices of `ifaces`: one `driver_reset` alert each. The first call
    /// only learns the dumps that are there. An unreadable directory gives nothing.
    pub fn dumps(&mut self, ifaces: &[String]) -> Vec<EventKind> {
        let Some(now) = sys::names(&self.sys.join("class/devcoredump")) else { return Vec::new() };
        let Some(seen) = self.dumps.replace(now.clone()) else { return Vec::new() };
        let devices: Vec<(&String, PathBuf)> =
            ifaces.iter().filter_map(|i| sys::real_path(&self.sys.join("class/net").join(i).join("device")).map(|d| (i, d))).collect();
        let mut out = Vec::new();
        for name in now.difference(&seen) {
            let failing = sys::real_path(&self.sys.join("class/devcoredump").join(name).join("failing_device"));
            if let Some((iface, _)) = devices.iter().find(|(_, d)| failing.as_ref().is_some_and(|f| f == d)) {
                let detail = format!("{iface}: firmware crash dump (devcoredump {})", name.to_string_lossy());
                out.push(EventKind::host_alert(HostAlertKind::DriverReset, detail, Some(iface.as_str())));
            }
        }
        out
    }

    /// The soft sign of `iface` from this read and the one before. `mlme_explains`: an AP
    /// disconnect, a timeout or a roam of `iface` in the last [`limits::MLME_EXPLAINS_S`].
    pub fn soft(&mut self, iface: &str, now: IfaceRead, mlme_explains: bool) -> Option<EventKind> {
        let prev = self.prev.insert(iface.to_string(), now.clone())?;
        let detail = soft_sign(&prev, &now, mlme_explains)?;
        Some(EventKind::host_alert(HostAlertKind::DriverResetSoft, format!("{iface}: {detail}"), Some(iface)))
    }
}

/// Why `now` after `prev` looks like a driver restart, or `None`.
fn soft_sign(prev: &IfaceRead, now: &IfaceRead, mlme_explains: bool) -> Option<String> {
    if let (Some(a), Some(b)) = (prev.rx_packets, now.rx_packets)
        && b < a
    {
        return Some(format!("received packet counter went back ({a} -> {b})"));
    }
    let carrier = matches!((prev.carrier_changes, now.carrier_changes), (Some(a), Some(b)) if b > a);
    let rejoined = matches!((prev.connected_s, now.connected_s), (Some(a), Some(b)) if b < a && b <= limits::SOFT_CONNECTED_MAX_S);
    let same_ap = prev.bssid.is_some() && prev.bssid == now.bssid;
    (carrier && rejoined && same_ap && !mlme_explains).then(|| {
        let (a, b) = (prev.connected_s.unwrap_or(0), now.connected_s.unwrap_or(0));
        format!("carrier changed and the connected time went back ({a} s -> {b} s) with the same access point")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{HostAlertCause, HostAlertKind};

    /// A fake sysfs with its device links. Unix: Windows has no such links and no `:` in a file name.
    #[cfg(unix)]
    struct Tree(PathBuf);

    #[cfg(unix)]
    impl Tree {
        fn new() -> Self {
            let t = Tree(std::env::temp_dir().join(format!("lw-sense-reset-watch-{}", uuid::Uuid::new_v4())));
            for (dev, iface) in [("pci0/0000:00:14.3", "wlo1"), ("pci0/0000:02:00.0", "eth0")] {
                std::fs::create_dir_all(t.0.join("devices").join(dev)).unwrap();
                std::fs::create_dir_all(t.0.join("class/net").join(iface)).unwrap();
                std::os::unix::fs::symlink(t.0.join("devices").join(dev), t.0.join("class/net").join(iface).join("device")).unwrap();
            }
            std::fs::create_dir_all(t.0.join("class/devcoredump")).unwrap();
            t
        }

        fn dump(&self, name: &str, dev: &str) {
            let d = self.0.join("class/devcoredump").join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::os::unix::fs::symlink(self.0.join("devices").join(dev), d.join("failing_device")).unwrap();
        }
    }

    #[cfg(unix)]
    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn alerts(evs: &[EventKind]) -> Vec<(HostAlertKind, Option<&str>, &str, Option<HostAlertCause>)> {
        evs.iter()
            .filter_map(|e| match e {
                EventKind::HostAlert { alert, iface, detail, cause } => Some((*alert, iface.as_deref(), detail.as_str(), *cause)),
                _ => None,
            })
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn h2_a_new_crash_dump_of_the_wifi_device_is_a_driver_reset() {
        let t = Tree::new();
        t.dump("devcd1", "pci0/0000:00:14.3");
        let mut w = ResetWatch::under(&t.0);
        let ifaces = ["wlo1".to_string(), "eth0".to_string()];
        assert_eq!(w.dumps(&ifaces), vec![], "a dump from before the run is old");
        assert_eq!(w.dumps(&ifaces), vec![], "nothing new");
        t.dump("devcd2", "pci0/0000:00:14.3");
        t.dump("devcd3", "pci0/0000:00:1f.6");
        assert_eq!(
            alerts(&w.dumps(&ifaces)),
            vec![(HostAlertKind::DriverReset, Some("wlo1"), "wlo1: firmware crash dump (devcoredump devcd2)", None)],
            "one alert for the Wi-Fi device; a dump of another device is not ours"
        );
        assert_eq!(w.dumps(&ifaces), vec![], "one alert per dump");
        assert_eq!(ResetWatch::under(&t.0.join("missing")).dumps(&ifaces), vec![], "no devcoredump class: nothing");
    }

    fn read(carrier: u64, rx: u64, bssid: &str, connected_s: u32) -> IfaceRead {
        IfaceRead { carrier_changes: Some(carrier), rx_packets: Some(rx), bssid: Some(bssid.into()), connected_s: Some(connected_s) }
    }

    #[test]
    fn h2_soft_signs_of_a_restart_with_the_same_interface() {
        let ap = "02:00:00:00:00:01";
        let rows: &[(&str, IfaceRead, IfaceRead, bool, Option<&str>)] = &[
            (
                "carrier +2, connected 3 s, same AP: soft reset",
                read(4, 900, ap, 600),
                read(6, 950, ap, 3),
                false,
                Some("wlo1: carrier changed and the connected time went back (600 s -> 3 s) with the same access point"),
            ),
            ("the same, after an AP disconnect or roam: a reconnect", read(4, 900, ap, 600), read(6, 950, ap, 3), true, None),
            ("another AP: a roam", read(4, 900, ap, 600), read(6, 950, "02:00:00:00:00:02", 3), false, None),
            ("no carrier change", read(4, 900, ap, 600), read(4, 950, ap, 3), false, None),
            ("connected time still long", read(4, 900, ap, 600), read(6, 950, ap, 40), false, None),
            ("steady", read(4, 900, ap, 600), read(4, 950, ap, 601), false, None),
            (
                "rx packets went back",
                read(4, 900, ap, 600),
                read(4, 12, ap, 601),
                true,
                Some("wlo1: received packet counter went back (900 -> 12)"),
            ),
            ("not connected before: no BSSID", IfaceRead { bssid: None, ..read(4, 900, ap, 600) }, read(6, 950, ap, 3), false, None),
            ("unreadable counters", IfaceRead::default(), IfaceRead::default(), false, None),
        ];
        for (name, prev, now, mlme, want) in rows {
            let mut w = ResetWatch::under(Path::new("/nonexistent"));
            assert_eq!(w.soft("wlo1", prev.clone(), false), None, "{name}: the first read has nothing to compare");
            let got = w.soft("wlo1", now.clone(), *mlme);
            let got = alerts(got.as_slice()).first().map(|(k, i, d, _)| (*k, i.map(str::to_string), d.to_string()));
            let want = want.map(|d| (HostAlertKind::DriverResetSoft, Some("wlo1".to_string()), d.to_string()));
            assert_eq!(got, want, "{name}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn reads_counters_from_sysfs_and_station_only_when_connected() {
        let t = Tree::new();
        std::fs::write(t.0.join("class/net/wlo1/carrier_changes"), "7\n").unwrap();
        std::fs::create_dir_all(t.0.join("class/net/wlo1/statistics")).unwrap();
        std::fs::write(t.0.join("class/net/wlo1/statistics/rx_packets"), "1234\n").unwrap();
        let st =
            WifiStation { iface: "wlo1".into(), connected: true, bssid: Some("aa".into()), connected_s: Some(9), ..Default::default() };
        let w = ResetWatch::under(&t.0);
        assert_eq!(
            w.read("wlo1", Some(&st)),
            IfaceRead { carrier_changes: Some(7), rx_packets: Some(1234), bssid: Some("aa".into()), connected_s: Some(9) }
        );
        let off = WifiStation { connected: false, ..st };
        assert_eq!(w.read("wlo1", Some(&off)), IfaceRead { carrier_changes: Some(7), rx_packets: Some(1234), ..Default::default() });
    }
}
