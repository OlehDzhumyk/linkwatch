//! The levels and changes of the system that are read each 60 s (task 0684): the clock rule, the sleep of the CPUs, swap
//! and the disk with the session.
//!
//! | Case | Stored | `not_seen` |
//! |---|---|---|
//! | Not due in this round | no group | - |
//! | A level with a value | the value, 0 also | - |
//! | A change (`disk_*`) | by the table in `transport.rs`, against the round before that was due | by the same table |
//! | The disk line has only zeros (`queue/iostats` = 0 from the start) | no `disk_*` | the names |
//! | The count of the disk was turned off later: its totals stay | as "did not change" | - |
//! | No file, no right, or no such value; the session is on tmpfs, btrfs or overlay, which have no line in `diskstats` | no field | the name |
//!
//! The name of the disk is only used to find its error count. It is in no record.

use super::sys;
use super::transport::{SourceRead, growth, outcome};
use crate::model::{CpuGovernor, ReaderName, RunCounters, SystemLevels};
use std::io;
use std::path::{Path, PathBuf};

const CPUS: &str = "sys/devices/system/cpu";

/// Reads, time of the reads in ms, writes, time of the writes in ms.
type DiskTotals = [u64; 4];

/// The system of one run: what the round before gave.
pub(super) struct SystemRead {
    /// The folder with the sessions.
    data: PathBuf,
    /// The device number of `data`. It is read until there is one: a new mount needs a new start of the service.
    device: Option<(u32, u32)>,
    /// The time and the disk totals of the round before.
    before: Option<(u64, Option<DiskTotals>)>,
}

impl SystemRead {
    pub(super) fn new(data: PathBuf) -> Self {
        Self { data, device: None, before: None }
    }

    /// Adds the group of this round to `out`, and gives the result of each source.
    pub(super) fn add(&mut self, root: &Path, mono_ns: u64, out: &mut RunCounters) -> [SourceRead; 5] {
        let governor = governor(root);
        let idle = idle_exit_us(root);
        let meminfo = sys::read(&root.join("proc/meminfo"));
        let [total, free] = ["SwapTotal:", "SwapFree:"].map(|name| meminfo_kb(meminfo.as_deref().ok()?, name));
        let disk = self.disk(root);
        let errors = match &disk {
            Ok((name, _)) => sys::read(&root.join("sys/fs/ext4").join(name).join("errors_count"))
                .and_then(|text| text.trim().parse::<u64>().map_err(|_| io::ErrorKind::InvalidData.into())),
            Err(e) => Err(e.kind().into()),
        };
        // The session is written to this disk, so zeros alone are no count.
        let counted =
            disk.as_ref().map_err(io::Error::kind).and_then(|(_, t)| if *t == [0; 4] { Err(io::ErrorKind::Unsupported) } else { Ok(*t) });
        let totals = counted.ok();
        let not_seen = &mut out.not_seen;
        let mut change = |name: &str, n: usize| {
            let at = |t: Option<DiskTotals>| t.and_then(|t| t.get(n).copied());
            growth(at(totals), self.before.map(|(_, t)| at(t)), || name.to_string(), not_seen)
        };
        let mut levels = SystemLevels {
            secs: self.before.map(|(at, _)| mono_ns.saturating_sub(at) as f64 / 1e9),
            disk_reads: change("disk_reads", 0),
            disk_read_ms: change("disk_read_ms", 1),
            disk_writes: change("disk_writes", 2),
            disk_write_ms: change("disk_write_ms", 3),
            ..Default::default()
        };
        let sources = [
            (ReaderName::CpuGovernor, outcome(&governor, true)),
            (ReaderName::CpuIdle, outcome(&idle, true)),
            (ReaderName::Swap, outcome(&meminfo, total.is_some())),
            (ReaderName::SessionDisk, counted.map(|_| ())),
            (ReaderName::FsErrors, outcome(&errors, true)),
        ];
        levels.cpu_governor = governor.ok();
        levels.cpu_idle_exit_us = idle.ok();
        levels.swap_total_kb = total;
        levels.swap_used_kb = total.zip(free).and_then(|(total, free)| total.checked_sub(free));
        levels.fs_errors = errors.ok();
        let there = [
            ("cpu_governor", levels.cpu_governor.is_some()),
            ("cpu_idle_exit_us", levels.cpu_idle_exit_us.is_some()),
            ("swap_total_kb", levels.swap_total_kb.is_some()),
            ("swap_used_kb", levels.swap_used_kb.is_some()),
            ("fs_errors", levels.fs_errors.is_some()),
        ];
        not_seen.extend(there.iter().filter(|(_, there)| !there).map(|(name, _)| name.to_string()));
        out.system = Some(Box::new(levels));
        self.before = Some((mono_ns, totals));
        sources
    }

    /// The name that sysfs gives to the disk with the session, and its totals.
    fn disk(&mut self, root: &Path) -> io::Result<(String, DiskTotals)> {
        let device = match self.device {
            Some(device) => device,
            None => *self.device.insert(sys::device(&self.data)?),
        };
        disk_line(&sys::read(&root.join("proc/diskstats"))?, device)
    }
}

/// The line `major minor name reads merged sectors ms writes merged sectors ms ...` of `device`. Without one the file
/// system has no block device of its own: that is no such source.
fn disk_line(text: &str, device: (u32, u32)) -> io::Result<(String, DiskTotals)> {
    let of_device = |line: &&[&str]| -> bool {
        let number = |n: usize| line.get(n).and_then(|w| w.parse::<u32>().ok());
        number(0).zip(number(1)) == Some(device)
    };
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split_whitespace().collect()).collect();
    let line = lines.iter().map(Vec::as_slice).find(of_device).ok_or(io::ErrorKind::NotFound)?;
    let number = |n: usize| line.get(n).and_then(|w| w.parse::<u64>().ok()).ok_or(io::ErrorKind::InvalidData);
    let name = line.get(2).ok_or(io::ErrorKind::InvalidData)?.replace('/', "!"); // as sysfs writes it
    Ok((name, [number(3)?, number(6)?, number(7)?, number(10)?]))
}

/// The entries `<word><number>` of `dir`, the highest number first. None of them is no such source.
fn numbered(dir: &Path, word: &str) -> io::Result<Vec<PathBuf>> {
    let mut found: Vec<(u32, PathBuf)> =
        sys::names(dir)?.into_iter().filter_map(|name| Some((name.strip_prefix(word)?.parse().ok()?, dir.join(&name)))).collect();
    found.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    if found.is_empty() { Err(io::ErrorKind::NotFound.into()) } else { Ok(found.into_iter().map(|(_, path)| path).collect()) }
}

/// The rule of all groups of CPUs. The kernel refuses the read of a group whose CPUs are all off, so one without a value
/// is left out.
fn governor(root: &Path) -> io::Result<CpuGovernor> {
    let read = |policy: PathBuf| Ok(governor_class(sys::read(&policy.join("scaling_governor"))?.trim()));
    let one = |a, b| if a == b { a } else { CpuGovernor::Mixed };
    fold(numbered(&root.join(CPUS).join("cpufreq"), "policy")?, read, one)
}

fn governor_class(name: &str) -> CpuGovernor {
    match name {
        "performance" => CpuGovernor::Performance,
        "powersave" => CpuGovernor::Powersave,
        "ondemand" => CpuGovernor::Ondemand,
        "conservative" => CpuGovernor::Conservative,
        "schedutil" => CpuGovernor::Schedutil,
        "userspace" => CpuGovernor::Userspace,
        _ => CpuGovernor::Other,
    }
}

/// The exit time of the deepest sleep that is on, of the CPU with the longest one. A CPU that is off can have no folder,
/// so one without a value is left out.
fn idle_exit_us(root: &Path) -> io::Result<u64> {
    fold(numbered(&root.join(CPUS), "cpu")?, |cpu| deepest_us(&cpu.join("cpuidle")), u64::max)
}

/// The values of `dirs` as one. An error: none of them gave a value.
fn fold<T>(dirs: Vec<PathBuf>, read: impl Fn(PathBuf) -> io::Result<T>, one: impl Fn(T, T) -> T) -> io::Result<T> {
    let mut failed: Option<io::Error> = None;
    let mut all = None;
    for dir in dirs {
        match read(dir) {
            Ok(value) => {
                all = Some(match all {
                    Some(before) => one(before, value),
                    None => value,
                });
            }
            // "Not found" can be a CPU that is off: another cause says more.
            Err(e) if failed.as_ref().is_none_or(|f| f.kind() == io::ErrorKind::NotFound) => failed = Some(e),
            Err(_) => {}
        }
    }
    all.ok_or_else(|| failed.unwrap_or(io::ErrorKind::NotFound.into()))
}

/// The states have a rising depth. `disable` is 0 for one that the kernel can use.
fn deepest_us(cpuidle: &Path) -> io::Result<u64> {
    for state in numbered(cpuidle, "state")? {
        if sys::read(&state.join("disable"))?.trim() == "0" {
            return sys::read(&state.join("latency"))?.trim().parse().map_err(|_| io::ErrorKind::InvalidData.into());
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

/// The number of a line `name:   123 kB`.
fn meminfo_kb(text: &str, name: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix(name))?.split_whitespace().next()?.parse().ok()
}

/// The processor says that a hypervisor runs this system. Only x86 has the list `flags`: without it nobody knows, and the
/// answer is no such source.
pub(super) fn virtual_machine(root: &Path) -> io::Result<bool> {
    let text = sys::read(&root.join("proc/cpuinfo"))?;
    let flags = text.lines().filter_map(|l| l.split_once(':')).find(|(name, _)| name.trim() == "flags");
    let (_, flags) = flags.ok_or(io::ErrorKind::NotFound)?;
    Ok(flags.split_whitespace().any(|f| f == "hypervisor"))
}
