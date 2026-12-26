//! The guest rules of what the measuring host did (task 0684): shares, changes and levels of the whole host, without a name
//! of a device, disk or program. The build stops here at a new field.

use crate::model::{CpuCounters, LinkInterrupts, OwnCounters, SystemLevels};

pub(super) fn keep_cpu_counters(c: &CpuCounters) {
    let CpuCounters {
        cpu_busiest_pct: _,
        cpu_irq_pct: _,
        cpu_softirq_pct: _,
        cpu_iowait_pct: _,
        cpu_steal_pct: _,
        procs_running: _,
        procs_blocked: _,
        net_softirqs: _,
        net_softirqs_busiest_pct: _,
        irq_stall_us: _,
    } = c;
}

/// The number of a CPU says nothing about the adapter.
pub(super) fn keep_link_interrupts(i: Option<&LinkInterrupts>) {
    if let Some(LinkInterrupts { count: _, busiest_cpu: _, busiest_pct: _ }) = i {}
}

pub(super) fn keep_own_counters(o: &OwnCounters) {
    let OwnCounters { own_cpu_ms: _, own_cpu_wait_us: _, own_forced_switches: _, own_rss_kb: _ } = o;
}

/// The error count of the file system is a raw total: it goes, as that of the transmit watchdog.
pub(super) fn strip_system_levels(s: &mut SystemLevels) {
    let SystemLevels {
        secs: _,
        cpu_governor: _,
        cpu_idle_exit_us: _,
        swap_total_kb: _,
        swap_used_kb: _,
        disk_reads: _,
        disk_read_ms: _,
        disk_writes: _,
        disk_write_ms: _,
        fs_errors,
    } = s;
    *fs_errors = None;
}
