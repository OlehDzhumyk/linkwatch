//! The host reads of Linux: `/proc`, `/sys`, the machine id and the runtime markers of the NTP
//! daemons. The pair for the other systems is `sys_other.rs`.

use super::clock::{ClockRead, chrony_tracking, clock_read_of};
use super::{known_thermal_hwmon, parse_rpi_throttled};
use std::path::Path;

/// The raw machine id. It must not leave `host` except as a hash.
pub(super) fn machine_id() -> Option<String> {
    std::fs::read_to_string("/etc/machine-id").or_else(|_| std::fs::read_to_string("/var/lib/dbus/machine-id")).ok()
}

/// The name of this host: `/proc/sys/kernel/hostname`, else `/etc/hostname`.
pub fn host_name() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .or_else(|_| std::fs::read_to_string("/etc/hostname"))
        .map(|s| s.trim().to_string())
        .ok()
}

/// The text of `/proc/<name>`.
pub(super) fn proc_text(name: &str) -> Option<String> {
    std::fs::read_to_string(Path::new("/proc").join(name)).ok()
}

/// Maximum plausible CPU/SoC/Wi-Fi temperature (°C) across `/sys/class/thermal` and known `/sys/class/hwmon` sensors.
pub fn read_max_temp_c() -> Option<f64> {
    let mut max_c: Option<f64> = None;
    if let Ok(rd) = std::fs::read_dir("/sys/class/thermal") {
        for e in rd.flatten() {
            let name = e.file_name();
            if name.to_str().is_some_and(|n| n.starts_with("thermal_zone"))
                && let Some(c) = read_millideg(&e.path().join("temp"))
            {
                max_c = Some(max_c.map_or(c, |m| m.max(c)));
            }
        }
    }
    if let Ok(rd) = std::fs::read_dir("/sys/class/hwmon") {
        for e in rd.flatten() {
            let Ok(hw_name) = std::fs::read_to_string(e.path().join("name")) else { continue };
            if !known_thermal_hwmon(&hw_name) {
                continue;
            }
            let Ok(files) = std::fs::read_dir(e.path()) else { continue };
            for f in files.flatten() {
                if f.file_name().to_str().is_some_and(|n| n.starts_with("temp") && n.ends_with("_input"))
                    && let Some(c) = read_millideg(&f.path())
                {
                    max_c = Some(max_c.map_or(c, |m| m.max(c)));
                }
            }
        }
    }
    max_c
}

fn read_millideg(path: &Path) -> Option<f64> {
    let raw: i64 = std::fs::read_to_string(path).ok()?.trim().parse().ok()?;
    let c = raw as f64 / 1000.0;
    (-20.0..=150.0).contains(&c).then_some(c)
}

/// Reads Raspberry Pi firmware throttle bitmask or hwmon undervoltage alarm, if present.
pub fn read_rpi_throttled() -> Option<u32> {
    let mut val =
        std::fs::read_to_string("/sys/devices/platform/soc/soc:firmware/get_throttled").ok().and_then(|s| parse_rpi_throttled(&s));
    if let Ok(rd) = std::fs::read_dir("/sys/class/hwmon") {
        for e in rd.flatten() {
            let alarm = e.path().join("in0_lcrit_alarm");
            if std::fs::read_to_string(alarm).is_ok_and(|s| s.trim() == "1") {
                val = Some(val.unwrap_or(0) | 0x1);
            }
        }
    }
    val
}

/// Active NTP time-sync daemon detected via its runtime marker, if any.
/// Note: `/run/chrony` reflects a running `chronyd` instance rather than individual poll lock state.
pub fn clock_sync_source() -> Option<&'static str> {
    if Path::new("/run/systemd/timesync/synchronized").exists() {
        return Some("systemd-timesyncd");
    }
    if std::fs::metadata("/run/chrony").is_ok() {
        return Some("chrony");
    }
    if Path::new("/run/ntpd.pid").exists() || Path::new("/run/openntpd").exists() {
        return Some("ntpd");
    }
    None
}

/// Whether the clock is NTP-synchronized: `Some(true)` only when a source says so. For chrony
/// this asks the daemon (H10: a running daemon that lost its servers is not a synchronized
/// clock). A daemon that cannot be asked (chrony with `cmdport 0`, ntpd) is `None`, unknown,
/// not synchronized (task 0541, audit f6). No daemon at all: `Some(false)`.
pub fn clock_synced() -> Option<bool> {
    clock_read().synced
}

/// [`clock_synced`] with the numbers of chrony, from one request (task 0667).
pub(super) fn clock_read() -> ClockRead {
    clock_read_of(clock_sync_source(), chrony_tracking)
}
