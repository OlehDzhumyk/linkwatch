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
/// count is not known: no line of the adapter (for example a USB adapter, whose interrupts are those of the USB
/// controller), other lines or CPUs than at the read before, or a lower counter. In a line without `secs` `count` is 0:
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
/// `own_cpu_wait_us` and `own_forced_switches` are lower limits: what a thread had after the read before is lost when it
/// ended before this read.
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
