//! The CPU clock (`cpufreq`) and the thermal throttle counters (x86) of `/sys/devices/system/cpu`.

use crate::link::read_u64;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The values of one read. None: no CPU gives the file.
#[derive(Debug, Default)]
pub(super) struct CpuRead {
    /// The highest current clock of one CPU.
    pub(super) khz: Option<u64>,
    /// The highest clock that the limits of now allow.
    pub(super) max_khz: Option<u64>,
    /// Counter of each CPU, by its number.
    pub(super) core_throttles: BTreeMap<u32, u64>,
    pub(super) package_throttles: BTreeMap<u32, u64>,
}

pub(super) fn read(root: &Path) -> CpuRead {
    let cpus = cpus(root);
    let highest = |file: &str| cpus.iter().filter_map(|(_, d)| read_u64(&d.join(file))).max();
    let each = |file: &str| cpus.iter().filter_map(|(n, d)| Some((*n, read_u64(&d.join(file))?))).collect();
    CpuRead {
        khz: highest("cpufreq/scaling_cur_freq"),
        max_khz: highest("cpufreq/scaling_max_freq"),
        core_throttles: each("thermal_throttle/core_throttle_count"),
        package_throttles: each("thermal_throttle/package_throttle_count"),
    }
}

/// The directories `cpu0`, `cpu1` and so on.
fn cpus(root: &Path) -> Vec<(u32, PathBuf)> {
    let Ok(dir) = std::fs::read_dir(root.join("sys/devices/system/cpu")) else { return Vec::new() };
    dir.filter_map(|e| e.ok()).filter_map(|e| Some((e.file_name().to_str()?.strip_prefix("cpu")?.parse().ok()?, e.path()))).collect()
}

/// The most new events of one CPU. None: no CPU has a read before, or every counter went down.
pub(super) fn most_new(now: &BTreeMap<u32, u64>, before: &BTreeMap<u32, u64>) -> Option<u64> {
    now.iter().filter_map(|(cpu, n)| n.checked_sub(*before.get(cpu)?)).max()
}
