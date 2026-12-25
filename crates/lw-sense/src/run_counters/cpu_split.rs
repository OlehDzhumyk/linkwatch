//! The work of the CPUs (task 0684): `/proc/stat`, `/proc/softirqs` and `/proc/pressure/irq`.
//!
//! | Case | Shares | `not_seen` |
//! |---|---|---|
//! | First read | 0 for each share that the file has | - |
//! | Another set of CPUs, or a lower counter | none | each share |
//! | Only `iowait` lower | the others | `cpu_iowait_pct` |
//! | A share of 0 | no field | - |
//! | No file, or no such column | none | the share |
//!
//! The rows of the counters are those of `transport.rs`.

use super::psi::Psi;
use super::sys;
use super::transport::{SourceRead, growth, kept, outcome};
use crate::model::{CpuCounters, ReaderName};
use std::path::Path;

/// The columns of a `cpuN` line before `guest`. `guest` and `guest_nice` are in `user` and `nice` already.
const COLUMNS: usize = 8;
/// The columns that each kernel has: user, nice, system, idle.
const COLUMNS_MIN: usize = 4;
const IDLE: usize = 3;
const IOWAIT: usize = 4;
const IRQ: usize = 5;
const SOFTIRQ: usize = 6;
const STEAL: usize = 7;
/// The kernel moves time between `idle` and `iowait` and cuts each one to a full tick, so their sum can be one or two
/// ticks lower while the CPU is busy. A larger step back is a counter that started again.
const IDLE_ROUNDING: u64 = 2;

/// One CPU: its number, and its columns in ticks since the boot.
type CpuTimes = (u32, Vec<u64>);
/// One CPU: its number, and its soft interrupts `NET_RX` and `NET_TX`, each a 32-bit counter.
type NetSoftirqs = (u32, [u32; 2]);

/// The raw values of one read. None: not there.
#[derive(Debug, Default)]
pub(super) struct CpuRead {
    cpus: Option<Vec<CpuTimes>>,
    running: Option<u64>,
    blocked: Option<u64>,
    softirqs: Option<Vec<NetSoftirqs>>,
    irq_stall_us: Option<u64>,
}

impl CpuRead {
    pub(super) fn read(root: &Path) -> (Self, [SourceRead; 3]) {
        let [stat, softirq_file, pressure] = ["stat", "softirqs", "pressure/irq"].map(|name| sys::read(&root.join("proc").join(name)));
        let text = stat.as_deref().unwrap_or_default();
        let level = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(' ')?.trim().parse().ok());
        let now = Self {
            cpus: cpu_times(text),
            running: level("procs_running"),
            blocked: level("procs_blocked"),
            softirqs: net_softirqs(softirq_file.as_deref().unwrap_or_default()),
            irq_stall_us: pressure.as_deref().ok().and_then(Psi::parse).and_then(|p| p.full_total_us),
        };
        let sources = [
            (ReaderName::ProcStat, outcome(&stat, now.cpus.is_some())),
            (ReaderName::Softirqs, outcome(&softirq_file, now.softirqs.is_some())),
            (ReaderName::IrqPressure, outcome(&pressure, now.irq_stall_us.is_some())),
        ];
        (now, sources)
    }

    /// The values since `before`. None: this is the first read.
    pub(super) fn since(&self, before: Option<&Self>, not_seen: &mut Vec<String>) -> CpuCounters {
        let shares = match before {
            None => self.cpus.as_deref().map(Shares::first),
            Some(b) => self.cpus.as_deref().zip(b.cpus.as_deref()).and_then(|(now, before)| Shares::between(now, before)),
        }
        .unwrap_or_default();
        let mut share = |name: &str, value| kept(value, before.is_none(), || name.to_string(), not_seen);
        let mut out = CpuCounters {
            cpu_busiest_pct: share("cpu_busiest_pct", shares.busiest),
            cpu_irq_pct: share("cpu_irq_pct", shares.irq),
            cpu_softirq_pct: share("cpu_softirq_pct", shares.softirq),
            cpu_iowait_pct: share("cpu_iowait_pct", shares.iowait),
            cpu_steal_pct: share("cpu_steal_pct", shares.steal),
            procs_running: self.running,
            procs_blocked: self.blocked,
            ..Default::default()
        };
        for (name, level) in [("procs_running", self.running), ("procs_blocked", self.blocked)] {
            if level.is_none() {
                not_seen.push(name.to_string());
            }
        }
        let softirqs = match before {
            None => self.softirqs.as_ref().map(|_| (0, None)),
            Some(b) => self.softirqs.as_deref().zip(b.softirqs.as_deref()).and_then(|(now, before)| softirqs_between(now, before)),
        };
        out.net_softirqs = kept(softirqs.map(|(sum, _)| sum), before.is_none(), || "net_softirqs".into(), not_seen);
        out.net_softirqs_busiest_pct = softirqs.and_then(|(_, busiest)| busiest);
        out.irq_stall_us = growth(self.irq_stall_us, before.map(|b| b.irq_stall_us), || "irq_stall_us".into(), not_seen);
        out
    }
}

/// `part` of `whole` in percent with two decimals. A part above 0 is never 0.
pub(super) fn percent(part: u64, whole: u64) -> f64 {
    if part == 0 {
        return 0.0;
    }
    ((part as f64 / whole as f64 * 10_000.0).round() / 100.0).max(0.01)
}

/// The sum of `counts`, and the place and the percent of the greatest one. No place without a count above 0.
pub(super) fn busiest(counts: &[u64]) -> (u64, Option<(usize, f64)>) {
    let sum = counts.iter().sum();
    // The first one of equal counts, so that two reads of the same work say the same CPU.
    let top = counts.iter().enumerate().rev().max_by_key(|(_, n)| **n).filter(|(_, n)| **n > 0);
    (sum, top.map(|(at, n)| (at, percent(*n, sum))))
}

/// The CPUs that are on. None: no such line, or one that does not parse.
fn cpu_times(text: &str) -> Option<Vec<CpuTimes>> {
    let cpu = |line: &str| -> Option<Option<CpuTimes>> {
        let (name, rest) = line.strip_prefix("cpu")?.split_once(' ')?;
        // `cpu  1 2 3`: the sum of all.
        (!name.is_empty()).then(|| {
            let columns: Vec<u64> = rest.split_whitespace().take(COLUMNS).map(str::parse).collect::<Result<_, _>>().ok()?;
            (columns.len() >= COLUMNS_MIN).then_some((name.parse().ok()?, columns))
        })
    };
    let cpus: Vec<CpuTimes> = text.lines().filter_map(cpu).collect::<Option<_>>()?;
    (!cpus.is_empty()).then_some(cpus)
}

/// Percent. None: not known, or no such column in this kernel.
#[derive(Debug, Default)]
struct Shares {
    busiest: Option<f64>,
    irq: Option<f64>,
    softirq: Option<f64>,
    iowait: Option<f64>,
    steal: Option<f64>,
}

impl Shares {
    /// 0 for each share that the file has.
    fn first(now: &[CpuTimes]) -> Self {
        let column = |n: usize| now.iter().all(|(_, c)| c.len() > n).then_some(0.0);
        Self { busiest: Some(0.0), irq: column(IRQ), softirq: column(SOFTIRQ), iowait: column(IOWAIT), steal: column(STEAL) }
    }

    /// None: the two reads are not of the same CPUs, or a counter started again, or no time went by.
    fn between(now: &[CpuTimes], before: &[CpuTimes]) -> Option<Self> {
        let same = now.len() == before.len() && now.iter().zip(before).all(|(a, b)| a.0 == b.0 && a.1.len() == b.1.len());
        if !same {
            return None;
        }
        let (mut all, mut columns, mut iowait_known, mut top) = (0, [0; COLUMNS], true, None::<f64>);
        for ((_, now), (_, before)) in now.iter().zip(before) {
            let (mut busy, mut idle) = (0, [0, 0]);
            for (n, (a, b)) in now.iter().zip(before).enumerate() {
                let grew = a.checked_sub(*b);
                match n {
                    IDLE => (idle[0], idle[1]) = (idle[0] + a, idle[1] + b),
                    IOWAIT => {
                        (idle[0], idle[1]) = (idle[0] + a, idle[1] + b);
                        iowait_known &= grew.is_some();
                    }
                    _ => busy += grew?,
                }
                if let Some(sum) = columns.get_mut(n) {
                    *sum += grew.unwrap_or(0);
                }
            }
            if idle[0] + IDLE_ROUNDING < idle[1] {
                return None;
            }
            let time = busy + idle[0].saturating_sub(idle[1]);
            all += time;
            if time > 0 {
                top = Some(top.unwrap_or(0.0).max(percent(busy, time)));
            }
        }
        let width = now.iter().map(|(_, c)| c.len()).min()?;
        let share = |n: usize| (width > n).then(|| percent(columns[n], all));
        Some(Self {
            busiest: Some(top?),
            irq: share(IRQ),
            softirq: share(SOFTIRQ),
            iowait: share(IOWAIT).filter(|_| iowait_known),
            steal: share(STEAL),
        })
    }
}

/// The CPUs of the title and their counts of the network lines. None: a line is not there or does not parse.
fn net_softirqs(text: &str) -> Option<Vec<NetSoftirqs>> {
    let mut lines = text.lines();
    let cpus: Vec<u32> = lines.next()?.split_whitespace().map(|w| w.strip_prefix("CPU")?.parse().ok()).collect::<Option<_>>()?;
    let mut rows = [None, None];
    for (name, rest) in lines.filter_map(|l| l.split_once(':')) {
        let row = match name.trim() {
            "NET_RX" => 0,
            "NET_TX" => 1,
            _ => continue,
        };
        rows[row] = rest.split_whitespace().map(str::parse).collect::<Result<Vec<u32>, _>>().ok().filter(|r| r.len() == cpus.len());
    }
    let [received, sent] = rows;
    let counts = received?.into_iter().zip(sent?).map(|(a, b)| [a, b]);
    (!cpus.is_empty()).then(|| cpus.into_iter().zip(counts).collect())
}

/// The sum, and the percent of the busiest CPU. These counters start again only at boot, so a lower value is a 32-bit
/// wrap (as in `softnet_change`). None: another set of CPUs.
fn softirqs_between(now: &[NetSoftirqs], before: &[NetSoftirqs]) -> Option<(u64, Option<f64>)> {
    let same = now.len() == before.len() && now.iter().zip(before).all(|(a, b)| a.0 == b.0);
    let grew = |(a, b): (&NetSoftirqs, &NetSoftirqs)| a.1.iter().zip(b.1).map(|(a, b)| u64::from(a.wrapping_sub(b))).sum();
    let counts: Vec<u64> = now.iter().zip(before).map(grew).collect();
    let (sum, top) = busiest(&counts);
    same.then_some((sum, top.map(|(_, pct)| pct)))
}
