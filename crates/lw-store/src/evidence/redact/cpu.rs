//! The bundle rules of what the measuring host did (task 0684): shares, counts and levels. No name of a device, disk, file
//! system or program is in the record.

use super::Obj;
use crate::model::{CpuCounters, LinkInterrupts, OwnCounters, SystemLevels};
use serde_json::Value;

pub(super) fn cpu_counters(c: &CpuCounters) -> Value {
    let CpuCounters {
        cpu_busiest_pct,
        cpu_irq_pct,
        cpu_softirq_pct,
        cpu_iowait_pct,
        cpu_steal_pct,
        procs_running,
        procs_blocked,
        net_softirqs,
        net_softirqs_busiest_pct,
        irq_stall_us,
    } = c;
    Obj::part()
        .put("cpu_busiest_pct", cpu_busiest_pct)
        .put("cpu_irq_pct", cpu_irq_pct)
        .put("cpu_softirq_pct", cpu_softirq_pct)
        .put("cpu_iowait_pct", cpu_iowait_pct)
        .put("cpu_steal_pct", cpu_steal_pct)
        .put("procs_running", procs_running)
        .put("procs_blocked", procs_blocked)
        .put("net_softirqs", net_softirqs)
        .put("net_softirqs_busiest_pct", net_softirqs_busiest_pct)
        .put("irq_stall_us", irq_stall_us)
        .done()
}

pub(super) fn link_interrupts(i: &LinkInterrupts) -> Value {
    let LinkInterrupts { count, busiest_cpu, busiest_pct } = i;
    Obj::part().put("count", count).put("busiest_cpu", busiest_cpu).put("busiest_pct", busiest_pct).done()
}

pub(super) fn own_counters(o: &OwnCounters) -> Value {
    let OwnCounters { own_cpu_ms, own_cpu_wait_us, own_forced_switches, own_rss_kb } = o;
    Obj::part()
        .put("own_cpu_ms", own_cpu_ms)
        .put("own_cpu_wait_us", own_cpu_wait_us)
        .put("own_forced_switches", own_forced_switches)
        .put("own_rss_kb", own_rss_kb)
        .done()
}

pub(super) fn system_levels(s: &SystemLevels) -> Value {
    let SystemLevels {
        secs,
        cpu_governor,
        cpu_idle_exit_us,
        swap_total_kb,
        swap_used_kb,
        disk_reads,
        disk_read_ms,
        disk_writes,
        disk_write_ms,
        fs_errors: _, // a raw total since the file system was made, as `TxWatchdog::total`
    } = s;
    Obj::part()
        .put("secs", secs)
        .put("cpu_governor", cpu_governor)
        .put("cpu_idle_exit_us", cpu_idle_exit_us)
        .put("swap_total_kb", swap_total_kb)
        .put("swap_used_kb", swap_used_kb)
        .put("disk_reads", disk_reads)
        .put("disk_read_ms", disk_read_ms)
        .put("disk_writes", disk_writes)
        .put("disk_write_ms", disk_write_ms)
        .done()
}
