//! What the measuring host itself did (task 0684): the CPUs, the interrupts, linkwatch, the clock rule, swap and the disk
//! of the session. The size of a record does not depend on the count of CPUs. No name of a device, disk, file system or
//! program is in it.
//!
//! How to read a value that is absent: docs/CONTRACTS.md, `counters.cpu`.

use super::*;

/// The work of the CPUs, in each line of 10 s that a version with task 0684 read.
///
/// A value is the one since the read before, except `procs_running` and `procs_blocked`. The rule for an absent field is
/// that of [`PacketCounters`], with a share of 0 % as "no change": it is left out, except in the first line of a run.
/// With its name in `not_seen` the value is not known: no such source, a lower counter, or another set of CPUs than at the
/// read before (a CPU went off or came back). Percent have two decimals; a share above 0 is never written as 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct CpuCounters {
    /// Percent of the time in which the busiest CPU was not idle (`/proc/stat`). Waiting for a disk is idle time; stolen
    /// time is busy time, because the CPU could not do other work. The mean of all CPUs is `cpu_pct` of the host sample.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_busiest_pct: Option<f64>,
    /// Percent of the time of all CPUs that hardware interrupts took (`irq`). A kernel without the accounting of
    /// interrupt time counts by samples, and can give 0 for many short interrupts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_irq_pct: Option<f64>,
    /// Percent of the time of all CPUs that soft interrupts took (`softirq`), for example the receive work of the network.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_softirq_pct: Option<f64>,
    /// Percent of the time of all CPUs that was idle while a program of that CPU waited for a disk (`iowait`). The kernel
    /// can lower this counter: the share is then not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_iowait_pct: Option<f64>,
    /// Percent of the time of all CPUs that the host of this virtual machine gave to others (`steal`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_steal_pct: Option<f64>,
    /// Threads that run or wait for a CPU now, the reader itself included (`procs_running`). A level: it is in each line, 0
    /// also. Absent: not read, and its name is in `not_seen`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procs_running: Option<u64>,
    /// Threads that wait for a disk now (`procs_blocked`). A level, as `procs_running`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procs_blocked: Option<u64>,
    /// Soft interrupts of the network, received and sent, on all CPUs (`NET_RX` and `NET_TX` of `/proc/softirqs`). One can
    /// handle many packets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net_softirqs: Option<u64>,
    /// Percent of `net_softirqs` on the CPU that had the most. Absent when `net_softirqs` is 0 or absent; its name is
    /// never in `not_seen`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net_softirqs_busiest_pct: Option<f64>,
    /// Microseconds in which interrupts took a CPU from a program that wanted to run (`full total` of
    /// `/proc/pressure/irq`, Linux 6.1 and later). Many kernels do not have the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irq_stall_us: Option<u64>,
}

/// The interrupts of one adapter since the read before (`/proc/interrupts`), in each line of 10 s. It has only the lines
/// that are certainly of this adapter: those of its PCI device, which a second port of the same device can share, or
/// those with the name of the interface.
///
/// An empty group says that no interrupt came, if `not_seen` does not have `<iface>:interrupts`. With that name the
/// count is not known: an interface without a device (veth, bridge), no line of the adapter (for example a USB adapter,
/// whose interrupts are those of the USB controller), a line that another interface of this host can also own (`lan-2`
/// beside `lan`), other lines or CPUs than at the read before, or a lower counter. In a line without `secs` `count` is 0:
/// the comparison starts there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LinkInterrupts {
    /// Interrupts on all CPUs. One can stand for many packets, and an adapter can work without them (NAPI polling).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
    /// The number of the CPU that had the most of them. Absent when `count` is 0 or absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busiest_cpu: Option<u32>,
    /// Percent of `count` on that CPU, with two decimals. Absent as `busiest_cpu`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busiest_pct: Option<f64>,
}

/// What linkwatch itself used and waited for, in each line of 10 s: all threads of the process, since the read before,
/// except `own_rss_kb`. The rule for an absent field is that of [`PacketCounters`].
///
/// `own_cpu_wait_us` and `own_forced_switches` are lower limits: a thread counts only between two reads in a row that both
/// have it. The part of a new thread before its first read, and the last part of one that ended, are not in the sum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct OwnCounters {
    /// Milliseconds of CPU time, in steps of 10 (`utime` and `stime` of `/proc/self/stat`), ended threads included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_cpu_ms: Option<u64>,
    /// Microseconds in which a thread could run and waited for a CPU (the second number of `schedstat`), the sum of all
    /// threads: with many of them it can be more than the time of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_cpu_wait_us: Option<u64>,
    /// Times that the kernel took the CPU from a thread that wanted to go on (`nonvoluntary_ctxt_switches`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_forced_switches: Option<u64>,
    /// Memory of the process in RAM now, in KiB (`VmRSS`). A level: it is in each line. Absent: not read, and its name is in
    /// `not_seen`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_rss_kb: Option<u64>,
}

/// The clock rule, the sleep of the CPUs, swap and the disk with the session, only in the lines of a round that read them
/// (each 60 s).
///
/// `disk_*` are changes since the round before, which `secs` covers, with the rule of [`PacketCounters`] for an absent
/// field. The other values are those of now: they are in each group, 0 also, and an absent one has its name in `not_seen`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct SystemLevels {
    /// Seconds that `disk_*` cover. Absent: the first round of the run. It is not the `secs` of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secs: Option<f64>,
    /// The rule by which the kernel sets the clock of the CPUs (`scaling_governor`). Its meaning depends on the driver:
    /// `powersave` of `intel_pstate` also raises the clock under load. Absent also in most virtual machines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_governor: Option<CpuGovernor>,
    /// Microseconds to leave the deepest sleep that is on (`latency` of `cpuidle`, a number of the driver, not a
    /// measurement), of the CPU with the longest one. 0: only the waiting loop is on. Absent: no driver for sleep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_idle_exit_us: Option<u64>,
    /// Swap space, in KiB (`SwapTotal`). 0: this host has no swap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_total_kb: Option<u64>,
    /// Used swap space, in KiB (`SwapTotal` less `SwapFree`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_used_kb: Option<u64>,
    /// Reads that the block device with the session completed, of all programs (`/proc/diskstats`). For this and the next
    /// three: a session on tmpfs, btrfs or overlay has no such line, and a disk with `queue/iostats` = 0 from the start has
    /// only zeros, so they are not known. When the count is turned off later, the totals stay: that reads as "did not
    /// change".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_reads: Option<u64>,
    /// Milliseconds that these reads took, the wait in the queue included, the sum of all reads: with many at the same time
    /// it can be more than `secs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_read_ms: Option<u64>,
    /// Writes that this device completed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_writes: Option<u64>,
    /// Milliseconds that these writes took, as `disk_read_ms`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_write_ms: Option<u64>,
    /// Errors that ext4 noted on the file system with the session since the last `fsck` that cleared them (`errors_count`):
    /// a total, not a change. Absent: another file system, or not read. Not in the bundle, and not for a guest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fs_errors: Option<u64>,
}

/// A clock rule of Linux. A class, not the text of the kernel: a module can have any name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CpuGovernor {
    Performance,
    Powersave,
    Ondemand,
    Conservative,
    Schedutil,
    Userspace,
    /// Two groups of CPUs have different rules.
    Mixed,
    /// Another name, or a value of a newer version.
    #[serde(other)]
    Other,
}
