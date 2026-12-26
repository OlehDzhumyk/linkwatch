//! The bundle rules of what the measuring host did (task 0684): shares, counts and levels. No name of a device, disk, file
//! system or program is in the record.

use super::Obj;
use crate::model::{CpuCounters, LinkInterrupts, OwnCounters, SystemLevels};
use serde_json::Value;

pub(super) fn cpu_counters(c: &CpuCounters) -> Value {
    put_each!(
        Obj::part(),
        c,
        CpuCounters {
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
        }
    )
    .done()
}

pub(super) fn link_interrupts(i: &LinkInterrupts) -> Value {
    put_each!(Obj::part(), i, LinkInterrupts { count, busiest_cpu, busiest_pct }).done()
}

pub(super) fn own_counters(o: &OwnCounters) -> Value {
    put_each!(Obj::part(), o, OwnCounters { own_cpu_ms, own_cpu_wait_us, own_forced_switches, own_rss_kb }).done()
}

pub(super) fn system_levels(s: &SystemLevels) -> Value {
    put_each!(
        Obj::part(),
        s,
        SystemLevels {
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
        }
    )
    .done()
}
