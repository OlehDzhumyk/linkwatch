//! The guest rules of what the measuring host did (task 0684): shares, changes and levels of the whole host, without a name
//! of a device, disk or program. The build stops here at a new field.

use crate::model::CpuCounters;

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
