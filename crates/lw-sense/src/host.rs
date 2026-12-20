//! Measuring host health (`host` stream): CPU, memory, disk, temperature,
//! Raspberry Pi throttling/undervoltage, clock sync and Wi-Fi power-save. Driver resets are found
//! each tick (`link::IfindexWatch`).
//!
//! Reads `/proc` and `/sys` directly and asks a local `chronyd` over its read-only UDP
//! command port; never spawns subprocesses and never panics.

use crate::model::{EventKind, HostAlertKind, HostSample};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

/// Stable pseudonymous host identifier (64-bit FNV-1a of `/etc/machine-id`).
/// Never writes or exposes the raw machine-id.
pub fn stable_host_id() -> Option<String> {
    let raw = std::fs::read_to_string("/etc/machine-id").or_else(|_| std::fs::read_to_string("/var/lib/dbus/machine-id")).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(fnv1a_hex(trimmed.as_bytes()))
}

fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Parses the aggregate `cpu ...` line from `/proc/stat` into `(busy_jiffies, total_jiffies)`.
pub fn parse_proc_stat(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find(|l| l.starts_with("cpu "))?;
    let cols: Vec<u64> = line.split_whitespace().skip(1).filter_map(|s| s.parse::<u64>().ok()).collect();
    if cols.len() < 4 {
        return None;
    }
    let total: u64 = cols.iter().copied().fold(0u64, u64::saturating_add);
    let idle = cols[3].saturating_add(*cols.get(4).unwrap_or(&0));
    Some((total.saturating_sub(idle), total))
}

/// Parses 1-minute load average from `/proc/loadavg`.
pub fn parse_loadavg(text: &str) -> Option<f64> {
    text.split_whitespace().next()?.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

/// Parses `/proc/meminfo` into `(used_pct, avail_mb)`.
pub fn parse_meminfo(text: &str) -> Option<(f64, u64)> {
    let mut total_kb: Option<u64> = None;
    let mut avail_kb: Option<u64> = None;
    let mut free_kb: Option<u64> = None;
    for line in text.lines() {
        let Some((k, rest)) = line.split_once(':') else { continue };
        let val = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok());
        match k {
            "MemTotal" => total_kb = val,
            "MemAvailable" => avail_kb = val,
            "MemFree" => free_kb = val,
            _ => {}
        }
    }
    let total = total_kb.filter(|&t| t > 0)?;
    let avail = avail_kb.or(free_kb)?;
    let used_pct = ((total.saturating_sub(avail)) as f64 / total as f64 * 100.0).clamp(0.0, 100.0);
    Some((used_pct, avail / 1024))
}

/// Parses Raspberry Pi `get_throttled` hex status (`0x...` or plain hex).
pub fn parse_rpi_throttled(text: &str) -> Option<u32> {
    let s = text.trim();
    let hex = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    if hex.is_empty() {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

fn known_thermal_hwmon(name: &str) -> bool {
    let n = name.trim();
    [
        "coretemp",
        "k10temp",
        "zenpower",
        "cpu_thermal",
        "soc_thermal",
        "acpitz",
        "x86_pkg_temp",
        "bcm2835",
        "rp1_adc",
        "mt7921",
        "iwlwifi",
        "ath",
        "rtw",
        "amdgpu",
    ]
    .iter()
    .any(|p| n.starts_with(p))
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

/// What a `Latch` reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    Started,
    Cleared,
}

/// Once-per-session announcer of one condition (docs/ADVISOR.md rule 4): it reports the first
/// start, then the first clear after that start, and nothing more. A condition that comes back
/// later in the same session stays silent: the first report already told the user.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Latch {
    started: bool,
    cleared: bool,
}

impl Latch {
    pub(crate) fn update(&mut self, on: bool) -> Option<Edge> {
        if on && !self.started {
            self.started = true;
            return Some(Edge::Started);
        }
        if !on && self.started && !self.cleared {
            self.cleared = true;
            return Some(Edge::Cleared);
        }
        None
    }
}

/// Text of the note that reports a cleared advisor condition. The notifier sender in
/// `run/observer.rs` recognises the prefix.
pub const ADVISOR_CLEARED_PREFIX: &str = "advisor: ";

/// Stateful host observer: computes CPU deltas and emits edge-triggered host alerts.
#[derive(Debug, Default)]
pub struct HostMonitor {
    prev_cpu: Option<(u64, u64)>,
    high_cpu_streak: u32,
    was_throttled: bool,
    was_low_mem: bool,
    /// Wi-Fi power-save, per interface.
    ps_latch: HashMap<String, Latch>,
    clock_latch: Latch,
    /// The power source and the VPN state of the sample before.
    edges: edges::Edges,
    /// The interface names of the run at the sample before (task 0219 r3 f4).
    monitored: BTreeSet<String>,
    /// Advisor risk codes the user accepted: their events are never emitted.
    accept: Vec<String>,
}

impl HostMonitor {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }

    /// A monitor that stays silent about the advisor conditions in `accept` (`[advisor] accept`).
    pub fn with_accept(accept: Vec<String>) -> Self {
        Self { accept, ..Self::default() }
    }

    /// Notes the monitored names of this round. A name that joins or leaves the set (hot-add,
    /// hot-remove) changes the tunnel state with no change of the network: the tunnel edge starts
    /// again, so that round gives no `vpn_up` / `vpn_down`.
    pub(crate) fn note_monitored(&mut self, monitored: &[String]) {
        let now: BTreeSet<String> = monitored.iter().cloned().collect();
        if now != self.monitored {
            self.edges.forget_tunnel();
            self.monitored = now;
        }
    }

    fn accepted(&self, code: &str) -> bool {
        self.accept.iter().any(|a| a == code)
    }

    /// One host sample; `disk_free_bytes` comes from the store adapter (no store import here).
    /// `monitored` are the interfaces of the run: a tunnel among them is a path, not a VPN.
    pub fn sample(
        &mut self,
        disk_free_bytes: Option<u64>,
        wifi_power_save: BTreeMap<String, bool>,
        monitored: &[String],
    ) -> (HostSample, Vec<EventKind>) {
        let cpu_raw = std::fs::read_to_string("/proc/stat").ok().and_then(|s| parse_proc_stat(&s));
        let cpu_pct = match (self.prev_cpu, cpu_raw) {
            (Some((b0, t0)), Some((b1, t1))) if t1 > t0 => {
                Some(((b1.saturating_sub(b0)) as f64 / (t1 - t0) as f64 * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        };
        if let Some(c) = cpu_raw {
            self.prev_cpu = Some(c);
        }
        let load1 = std::fs::read_to_string("/proc/loadavg").ok().and_then(|s| parse_loadavg(&s));
        let mem = std::fs::read_to_string("/proc/meminfo").ok().and_then(|s| parse_meminfo(&s));
        let (mem_used_pct, mem_avail_mb) = match mem {
            Some((u, a)) => (Some(u), Some(a)),
            None => (None, None),
        };
        let temp_c = read_max_temp_c();
        let rpi_throttled = read_rpi_throttled();
        let clock_synced = clock_synced();
        self.note_monitored(monitored);
        let (power, vpn) = (crate::power::read(Path::new("/")), crate::tunnel::read(monitored));
        self.evaluate(HostSample {
            cpu_pct,
            load1,
            mem_used_pct,
            mem_avail_mb,
            disk_free_bytes,
            temp_c,
            rpi_throttled,
            throttled: false,
            clock_synced,
            wifi_power_save,
            on_battery: power.on_battery,
            power_profile: power.profile,
            tunnel_up: vpn.tunnel_up,
            vpn_default_route: vpn.default_route,
        })
    }

    pub(crate) fn evaluate(&mut self, mut sample: HostSample) -> (HostSample, Vec<EventKind>) {
        let mut events = Vec::new();
        let rpi_active = sample.rpi_throttled.is_some_and(|v| v & 0x0f != 0);
        let over_temp = sample.temp_c.is_some_and(|t| t >= 95.0);
        let throttled = rpi_active || over_temp;
        sample.throttled = throttled;

        if throttled && !self.was_throttled {
            let undervolt = sample.rpi_throttled.is_some_and(|v| v & 0x1 != 0);
            let alert = if undervolt { HostAlertKind::Undervoltage } else { HostAlertKind::ThermalThrottle };
            let detail = format!("rpi_throttled={:?}, temp_c={:?}", sample.rpi_throttled.map(|v| format!("0x{v:x}")), sample.temp_c);
            events.push(EventKind::host_alert(alert, detail, None));
        }
        self.was_throttled = throttled;

        if sample.cpu_pct.is_some_and(|c| c >= 92.0) {
            self.high_cpu_streak += 1;
            if self.high_cpu_streak == 3 {
                events.push(EventKind::host_alert(
                    HostAlertKind::HighCpu,
                    format!("CPU usage {:.1}%", sample.cpu_pct.unwrap_or(0.0)),
                    None,
                ));
            }
        } else {
            self.high_cpu_streak = 0;
        }

        let low_mem = sample.mem_used_pct.is_some_and(|m| m >= 95.0);
        if low_mem && !self.was_low_mem {
            events.push(EventKind::host_alert(
                HostAlertKind::LowMemory,
                format!("memory {:.1}% used ({:?} MB free)", sample.mem_used_pct.unwrap_or(0.0), sample.mem_avail_mb),
                None,
            ));
        }
        self.was_low_mem = low_mem;

        if !self.accepted("wifi_power_save") {
            for (iface, &on) in &sample.wifi_power_save {
                match self.ps_latch.entry(iface.clone()).or_default().update(on) {
                    Some(Edge::Started) => events.push(EventKind::host_alert(
                        HostAlertKind::WifiPowerSave,
                        format!("{iface}: Wi-Fi power_save is ON (spoils: latency numbers; can double RTT and add jitter)"),
                        Some(iface.as_str()),
                    )),
                    Some(Edge::Cleared) => events.push(EventKind::Note {
                        text: format!("{ADVISOR_CLEARED_PREFIX}wifi_power_save cleared on {iface}: power_save is off again"),
                    }),
                    None => {}
                }
            }
        }
        // `None` = state unknown: no change.
        if let (Some(synced), false) = (sample.clock_synced, self.accepted("clock_unsynced")) {
            match self.clock_latch.update(!synced) {
                Some(Edge::Started) => events.push(EventKind::host_alert(
                    HostAlertKind::ClockUnsynced,
                    "clock lost NTP synchronization (spoils: cross-device compare and router-log matching)",
                    None,
                )),
                Some(Edge::Cleared) => {
                    events.push(EventKind::Note { text: format!("{ADVISOR_CLEARED_PREFIX}clock_unsynced cleared: NTP synchronized again") })
                }
                None => {}
            }
        }

        events.extend(self.edges.update(&sample));
        (sample, events)
    }
}

#[cfg(test)]
mod tests;

mod clock;
pub use clock::{ChronyTracking, chrony_tracking, clock_sync_source, clock_synced};
#[cfg(test)]
use clock::{chrony_float, chrony_tracking_request, parse_chrony_tracking};
mod edges;
mod mem_total;
pub use mem_total::{mem_total_bytes, parse_mem_total};
