//! The bundle rules of what the measuring host did (task 0684): shares, counts and levels. No name of a device, disk, file
//! system or program is in the record.

use super::Obj;
use crate::model::{CpuCounters, LinkInterrupts};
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
