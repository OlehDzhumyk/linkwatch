//! The record `counters`: the host, its links and linkwatch itself, read each 10 s
//! (`crates/lw-model/src/model/run_counters.rs`, `transport_counters.rs`, `cpu_counters.rs`). How to read an absent value:
//! docs/CONTRACTS.md, `counters.*`. The analysis reads none of them.

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

const LINE: Source = Source {
    scope: Scope::Host,
    period: Period::Rule("each 10 s, when intervals.host_s is not 0"),
    reader: "lw-sense: run_counters.rs, Collector",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
const LINK: Source = Source { scope: Scope::Path, ..LINE };
const WATCHDOG: Source = Source { reader: "lw-sense: tx_watchdog.rs", ..LINK };
const INTERRUPTS: Source = Source { reader: "lw-sense: run_counters/irq.rs", ..LINK };
const IGMP: Source = Source { period: Period::Seconds(60), reader: "lw-sense: run_counters/levels.rs", ..LINK };
/// The states of task 0424.
const SENTINEL: Source = Source { reader: "lw-sense: sentinels.rs", ..LINE };
const PCIE: Source = Source { scope: Scope::Path, period: Period::Seconds(60), reader: "lw-sense: sentinels/pcie.rs", ..LINE };
const CPU: Source = Source { reader: "lw-sense: run_counters/cpu_split.rs", ..LINE };
const OWN: Source = Source { scope: Scope::Process, reader: "lw-sense: run_counters/own.rs", ..LINE };
const LEVELS: Source = Source { period: Period::Seconds(60), reader: "lw-sense: run_counters/levels.rs", ..LINE };
const SYSTEM: Source = Source { reader: "lw-sense: run_counters/system.rs", ..LEVELS };
const ONCE: Source = Source { period: Period::RunStart, ..LEVELS };
const SNMP: Source = Source { reader: "lw-sense: run_counters/transport.rs", ..LINE };
/// Counts that linkwatch makes in memory and puts into the next line.
const ECHO: Source = Source { scope: Scope::Process, reader: "lw-run: counters_task/echo.rs", platforms: Platforms::All, ..LINE };
const TRACE: Source = Source { reader: "lw-run: counters_task.rs, record", ..ECHO };

const CHANGE: Kind = K::Counter(Since::ReadBefore);
const LEVEL: Kind = K::Level(Hold::NextRead);
/// A word or a number about the time since the read before.
const BEFORE: Kind = K::Level(Hold::PeriodBefore);
const SECS: Base = B::Time("counters.secs");
const DISK_SECS: Base = B::Time("counters.system.secs");
const NONE: FirstReader = F::CollectedOnly;

/// Host and link counters: absent is "not known", never "no change".
const COUNT: &[NotRead] = &[N::NotSeenName, N::NoComparison];
const SEEN: &[NotRead] = &[N::NotSeenName];
/// The groups of tasks 0683 and 0684.
const GROUP: &[NotRead] = &[N::Absent, N::NotSeenName, N::ReaderState];
const GROUP_60: &[NotRead] = &[N::NotDue, N::Absent, N::NotSeenName, N::ReaderState];
/// A counter of these groups: absent and not in `not_seen` is "it did not change".
const PACKET: &[NotRead] = &[N::AbsentUnchanged, N::NotSeenName, N::FirstIsZero, N::NoGroup, N::ReaderState];
/// A percent of `cpu`: 0 is not written, and the first line of a run has no comparison.
const SHARE: &[NotRead] = &[N::AbsentZero, N::NotSeenName, N::FirstIsZero, N::NoGroup, N::ReaderState];
/// A level of these groups: it is in each group, 0 also.
const STATE: &[NotRead] = &[N::NotSeenName, N::NoGroup, N::ReaderState];
/// As `STATE`, for a value whose source has no `reader_state`.
const STATE_NO_CAUSE: &[NotRead] = &[N::NotSeenName, N::NoGroup];
/// `grew` of the watchdog. A lower limit or a gap is in `why` too.
const WATCHDOG_WHY: &[NotRead] = &[N::CauseIn("counters.links[].tx_watchdog.why"), N::NoGroup];

pub(super) const ROWS: &[Row] = &[
    row("counters", K::Group, U::None, B::None, &[N::NoLine], NONE, &LINE),
    row("counters.secs", CHANGE, U::Seconds, B::None, &[N::NoComparison, N::NotSeenName], NONE, &LINE),
    // Absent: each source gave a value.
    row("counters.not_seen", K::List, U::Name, B::None, &[N::NothingThere], NONE, &LINE),
    row("counters.virtual_machine", LEVEL, U::YesNo, B::None, &[N::NotDue, N::NotSeenName, N::ReaderState], NONE, &ONCE),
    row("counters.echo_wrong_token", CHANGE, U::Count, B::NotStored("all echo probes of linkwatch"), &[N::AbsentZero], NONE, &ECHO),
    row("counters.echo_late_unwatched", CHANGE, U::Count, B::NotKnown, &[N::AbsentZero], NONE, &ECHO),
    // The links.
    row("counters.links", K::List, U::None, B::None, &[N::EmptyList, N::NotSeenName], NONE, &LINK),
    row("counters.links[].iface", K::Key, U::Name, B::None, &[N::Never], NONE, &LINK),
    row("counters.links[].carrier_changes", CHANGE, U::Count, SECS, COUNT, NONE, &LINK),
    row("counters.links[].rx_errors", CHANGE, U::Count, SECS, COUNT, NONE, &LINK),
    row("counters.links[].tx_errors", CHANGE, U::Count, SECS, COUNT, NONE, &LINK),
    row("counters.links[].rx_dropped", CHANGE, U::Count, SECS, COUNT, NONE, &LINK),
    row("counters.links[].tx_dropped", CHANGE, U::Count, SECS, COUNT, NONE, &LINK),
    row("counters.links[].rx_crc_errors", CHANGE, U::Count, SECS, COUNT, NONE, &LINK),
    // Wi-Fi and a port with no carrier: absent, and the name is not in `not_seen`.
    row("counters.links[].speed_mbps", LEVEL, U::MbitPerSecond, B::None, &[N::NotSeenName, N::Absent], NONE, &LINK),
    row("counters.links[].duplex", LEVEL, U::Word, B::None, &[N::NotSeenName, N::Absent], NONE, &LINK),
    row("counters.links[].packets", K::Group, U::None, B::None, &[N::Absent, N::NotSeenName], NONE, &LINK),
    row(
        "counters.links[].packets.tx_packets",
        CHANGE,
        U::Count,
        SECS,
        &[N::AbsentUnchanged, N::NotSeenName, N::FirstIsZero, N::NoGroup],
        NONE,
        &LINK,
    ),
    row(
        "counters.links[].packets.rx_multicast",
        CHANGE,
        U::Count,
        SECS,
        &[N::AbsentUnchanged, N::NotSeenName, N::FirstIsZero, N::NoGroup],
        NONE,
        &LINK,
    ),
    row("counters.links[].igmp", K::Group, U::None, B::None, &[N::NotDue, N::NotSeenName, N::ReaderState], NONE, &IGMP),
    row("counters.links[].igmp.groups", LEVEL, U::Count, B::None, &[N::NoGroup], NONE, &IGMP),
    row("counters.links[].igmp.querier", LEVEL, U::Word, B::None, &[N::NoGroup], NONE, &IGMP),
    row("counters.links[].interrupts", K::Group, U::None, B::None, &[N::Absent, N::NotSeenName], NONE, &INTERRUPTS),
    row("counters.links[].interrupts.count", CHANGE, U::Count, SECS, PACKET, NONE, &INTERRUPTS),
    // Absent: `count` is 0 or absent.
    row(
        "counters.links[].interrupts.busiest_cpu",
        BEFORE,
        U::Number,
        B::None,
        &[N::NothingThere, N::Absent, N::NoGroup],
        NONE,
        &INTERRUPTS,
    ),
    row(
        "counters.links[].interrupts.busiest_pct",
        BEFORE,
        U::Percent,
        B::Field("counters.links[].interrupts.count"),
        &[N::NothingThere, N::Absent, N::NoGroup],
        NONE,
        &INTERRUPTS,
    ),
    row("counters.links[].tx_watchdog", K::Group, U::None, B::None, GROUP, NONE, &WATCHDOG),
    row("counters.links[].tx_watchdog.queues", LEVEL, U::Count, B::None, &[N::NoGroup], NONE, &WATCHDOG),
    // Absent in the group: removed for a guest. The stored line has it.
    row("counters.links[].tx_watchdog.total", K::Counter(Since::InterfaceStart), U::Count, B::NotKnown, &[N::NoGroup], NONE, &WATCHDOG),
    // `secs` of the line does not apply: the growth since the last line that has the field.
    row("counters.links[].tx_watchdog.grew", CHANGE, U::Count, B::NotKnown, WATCHDOG_WHY, NONE, &WATCHDOG),
    // Absent: no limit applies to `grew`.
    row("counters.links[].tx_watchdog.why", BEFORE, U::Word, B::None, &[N::NothingThere, N::NoGroup], NONE, &WATCHDOG),
    row("counters.links[].tx_watchdog.meaning", LEVEL, U::Word, B::None, &[N::NoGroup], NONE, &WATCHDOG),
    // The host.
    // Always there. It is empty in the line of a read that did not come in time.
    row("counters.host", K::Group, U::None, B::None, &[N::NotSeenName], NONE, &LINE),
    row("counters.host.tcp_retrans", CHANGE, U::Count, B::Field("counters.packets.tcp_out_segs"), COUNT, NONE, &LINE),
    row("counters.host.icmp_in_errors", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.udp_rcvbuf_errors", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.icmp6_in_errors", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.udp6_in_errors", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.udp6_rcvbuf_errors", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.ip6_in_discards", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.ip6_out_discards", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.ip6_out_no_routes", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.softnet_dropped", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.softnet_time_squeeze", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.oom_kills", CHANGE, U::Count, SECS, COUNT, NONE, &LINE),
    row("counters.host.swap_in", CHANGE, U::Pages, SECS, COUNT, NONE, &LINE),
    row("counters.host.swap_out", CHANGE, U::Pages, SECS, COUNT, NONE, &LINE),
    row("counters.host.cpu_stall_us", CHANGE, U::Microseconds, SECS, COUNT, NONE, &LINE),
    row("counters.host.io_stall_us", CHANGE, U::Microseconds, SECS, COUNT, NONE, &LINE),
    row("counters.host.memory_stall_us", CHANGE, U::Microseconds, SECS, COUNT, NONE, &LINE),
    // 0 on each kernel since 5.13: no result.
    row("counters.host.cpu_full_stall_us", CHANGE, U::Microseconds, SECS, COUNT, NONE, &LINE),
    row("counters.host.io_full_stall_us", CHANGE, U::Microseconds, SECS, COUNT, NONE, &LINE),
    row("counters.host.memory_full_stall_us", CHANGE, U::Microseconds, SECS, COUNT, NONE, &LINE),
    row("counters.host.rfkill", K::List, U::None, B::None, &[N::NotSeenName, N::NothingThere], NONE, &SENTINEL),
    row("counters.host.rfkill[].kind", K::Key, U::Word, B::None, &[N::Placeholder("")], NONE, &SENTINEL),
    row("counters.host.rfkill[].soft", LEVEL, U::YesNo, B::None, SEEN, NONE, &SENTINEL),
    row("counters.host.rfkill[].hard", LEVEL, U::YesNo, B::None, SEEN, NONE, &SENTINEL),
    row("counters.host.power_supplies", K::List, U::None, B::None, &[N::NotSeenName, N::NothingThere], NONE, &SENTINEL),
    row("counters.host.power_supplies[].kind", K::Key, U::Word, B::None, &[N::Never], NONE, &SENTINEL),
    // Another kind has none; a failed read looks the same, and `not_seen` does not name it.
    row("counters.host.power_supplies[].online", LEVEL, U::YesNo, B::None, &[N::NothingThere, N::Absent], NONE, &SENTINEL),
    row("counters.host.power_supplies[].status", LEVEL, U::Word, B::None, &[N::NothingThere, N::Absent], NONE, &SENTINEL),
    row("counters.host.cpu_khz", LEVEL, U::Khz, B::Field("counters.host.cpu_max_khz"), SEEN, NONE, &SENTINEL),
    row("counters.host.cpu_max_khz", LEVEL, U::Khz, B::None, SEEN, NONE, &SENTINEL),
    // Of the CPU that had the most.
    row("counters.host.core_throttles", CHANGE, U::Count, SECS, COUNT, NONE, &SENTINEL),
    row("counters.host.package_throttles", CHANGE, U::Count, SECS, COUNT, NONE, &SENTINEL),
    row("counters.host.tunnel_up", LEVEL, U::YesNo, B::None, SEEN, NONE, &SENTINEL),
    row("counters.host.vpn_active", LEVEL, U::YesNo, B::None, SEEN, NONE, &SENTINEL),
    row("counters.host.pcie_errors", K::List, U::None, B::None, &[N::NotDue, N::NothingThere], NONE, &PCIE),
    row("counters.host.pcie_errors[].iface", K::Key, U::Name, B::None, &[N::Never], NONE, &PCIE),
    row("counters.host.pcie_errors[].correctable", CHANGE, U::Count, B::NotKnown, COUNT, NONE, &PCIE),
    row("counters.host.pcie_errors[].nonfatal", CHANGE, U::Count, B::NotKnown, COUNT, NONE, &PCIE),
    row("counters.host.pcie_errors[].fatal", CHANGE, U::Count, B::NotKnown, COUNT, NONE, &PCIE),
    row("counters.host.trace_dropped", CHANGE, U::Count, B::NotKnown, &[N::AbsentZero], NONE, &TRACE),
    // The CPUs.
    row("counters.cpu", K::Group, U::None, B::None, GROUP, NONE, &CPU),
    row("counters.cpu.cpu_busiest_pct", BEFORE, U::Percent, B::NotStored("the time of the busiest CPU"), SHARE, NONE, &CPU),
    row("counters.cpu.cpu_irq_pct", BEFORE, U::Percent, B::NotStored("the time of all CPUs"), SHARE, NONE, &CPU),
    row("counters.cpu.cpu_softirq_pct", BEFORE, U::Percent, B::NotStored("the time of all CPUs"), SHARE, NONE, &CPU),
    row("counters.cpu.cpu_iowait_pct", BEFORE, U::Percent, B::NotStored("the time of all CPUs"), SHARE, NONE, &CPU),
    row("counters.cpu.cpu_steal_pct", BEFORE, U::Percent, B::NotStored("the time of all CPUs"), SHARE, NONE, &CPU),
    row("counters.cpu.procs_running", LEVEL, U::Count, B::None, STATE, NONE, &CPU),
    row("counters.cpu.procs_blocked", LEVEL, U::Count, B::None, STATE, NONE, &CPU),
    row("counters.cpu.net_softirqs", CHANGE, U::Count, SECS, PACKET, NONE, &CPU),
    // Absent: `net_softirqs` is 0 or absent.
    row(
        "counters.cpu.net_softirqs_busiest_pct",
        BEFORE,
        U::Percent,
        B::Field("counters.cpu.net_softirqs"),
        &[N::NothingThere, N::Absent, N::NoGroup],
        NONE,
        &CPU,
    ),
    row("counters.cpu.irq_stall_us", CHANGE, U::Microseconds, SECS, PACKET, NONE, &CPU),
    // linkwatch itself.
    row("counters.own", K::Group, U::None, B::None, GROUP, NONE, &OWN),
    row("counters.own.own_cpu_ms", CHANGE, U::Milliseconds, SECS, PACKET, NONE, &OWN),
    row("counters.own.own_cpu_wait_us", CHANGE, U::Microseconds, SECS, PACKET, NONE, &OWN),
    row("counters.own.own_forced_switches", CHANGE, U::Count, SECS, PACKET, NONE, &OWN),
    row("counters.own.own_rss_kb", LEVEL, U::Kibibytes, B::None, STATE, NONE, &OWN),
    // The levels of 60 s.
    row("counters.sockets", K::Group, U::None, B::None, GROUP_60, NONE, &LEVELS),
    row("counters.sockets.sockets_used", LEVEL, U::Count, B::None, STATE, NONE, &LEVELS),
    row("counters.sockets.tcp_inuse", LEVEL, U::Count, B::None, STATE, NONE, &LEVELS),
    row("counters.sockets.tcp_orphan", LEVEL, U::Count, B::None, STATE, NONE, &LEVELS),
    row("counters.sockets.tcp_tw", LEVEL, U::Count, B::None, STATE, NONE, &LEVELS),
    row("counters.sockets.tcp_alloc", LEVEL, U::Count, B::None, STATE, NONE, &LEVELS),
    row("counters.sockets.udp_inuse", LEVEL, U::Count, B::None, STATE, NONE, &LEVELS),
    row("counters.sockets.tcp_mem_pages", LEVEL, U::Pages, B::Field("counters.tcp_settings.tcp_mem"), STATE, NONE, &LEVELS),
    row("counters.sockets.udp_mem_pages", LEVEL, U::Pages, B::None, STATE, NONE, &LEVELS),
    row("counters.sockets.tcp6_inuse", LEVEL, U::Count, B::None, STATE_NO_CAUSE, NONE, &LEVELS),
    row("counters.sockets.udp6_inuse", LEVEL, U::Count, B::None, STATE_NO_CAUSE, NONE, &LEVELS),
    row("counters.sockets.conntrack_count", LEVEL, U::Count, B::Field("counters.sockets.conntrack_max"), STATE, NONE, &LEVELS),
    row("counters.sockets.conntrack_max", LEVEL, U::Count, B::None, STATE_NO_CAUSE, NONE, &LEVELS),
    row("counters.tcp_settings", K::Group, U::None, B::None, &[N::NotDue, N::NotSeenName, N::ReaderState], NONE, &ONCE),
    row("counters.tcp_settings.tcp_congestion", LEVEL, U::Word, B::None, STATE_NO_CAUSE, NONE, &ONCE),
    row("counters.tcp_settings.tcp_ecn", LEVEL, U::Number, B::None, STATE_NO_CAUSE, NONE, &ONCE),
    row("counters.tcp_settings.tcp_rmem", LEVEL, U::Bytes, B::None, STATE_NO_CAUSE, NONE, &ONCE),
    row("counters.tcp_settings.tcp_wmem", LEVEL, U::Bytes, B::None, STATE_NO_CAUSE, NONE, &ONCE),
    row("counters.tcp_settings.tcp_mem", LEVEL, U::Pages, B::None, STATE_NO_CAUSE, NONE, &ONCE),
    row("counters.system", K::Group, U::None, B::None, GROUP_60, NONE, &SYSTEM),
    row("counters.system.secs", CHANGE, U::Seconds, B::None, &[N::NoComparison, N::NoGroup], NONE, &SYSTEM),
    row("counters.system.cpu_governor", LEVEL, U::Word, B::None, STATE, NONE, &SYSTEM),
    row("counters.system.cpu_idle_exit_us", LEVEL, U::Microseconds, B::None, STATE, NONE, &SYSTEM),
    row("counters.system.swap_total_kb", LEVEL, U::Kibibytes, B::None, STATE, NONE, &SYSTEM),
    row("counters.system.swap_used_kb", LEVEL, U::Kibibytes, B::Field("counters.system.swap_total_kb"), STATE, NONE, &SYSTEM),
    row("counters.system.disk_reads", CHANGE, U::Count, DISK_SECS, PACKET, NONE, &SYSTEM),
    row("counters.system.disk_read_ms", CHANGE, U::Milliseconds, B::Field("counters.system.disk_reads"), PACKET, NONE, &SYSTEM),
    row("counters.system.disk_writes", CHANGE, U::Count, DISK_SECS, PACKET, NONE, &SYSTEM),
    row("counters.system.disk_write_ms", CHANGE, U::Milliseconds, B::Field("counters.system.disk_writes"), PACKET, NONE, &SYSTEM),
    row(
        "counters.system.fs_errors",
        K::Counter(Since::Other("the last fsck that cleared it")),
        U::Count,
        B::NotKnown,
        STATE,
        NONE,
        &SYSTEM,
    ),
];

/// The packets of the host (task 0683). Each count was read in the doc comment of its field.
pub(super) const PACKETS: &[Row] = &[
    row("counters.packets", K::Group, U::None, B::None, GROUP, NONE, &SNMP),
    row("counters.packets.icmp_in_dest_unreachs", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.icmp_in_param_probs", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.icmp_in_redirects", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.icmp_in_src_quenchs", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.icmp_in_time_excds", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.icmp_out_dest_unreachs", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.icmp_out_param_probs", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.icmp_out_redirects", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.icmp_out_src_quenchs", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.icmp_out_time_excds", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.ip_in_bcast_pkts", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.ip_in_ce_pkts", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.ip_in_csum_errors", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.ip_in_discards", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.ip_in_hdr_errors", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.ip_in_mcast_pkts", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.ip_in_no_routes", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.ip_out_discards", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.ip_out_no_routes", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_abort_on_memory", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_abort_on_timeout", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_attempt_fails", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_backlog_drop", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    // A level, in each line.
    row("counters.packets.tcp_curr_estab", LEVEL, U::Count, B::None, STATE, NONE, &SNMP),
    row("counters.packets.tcp_estab_resets", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    // Packets after GRO, not segments: no share with `tcp_out_segs`.
    row("counters.packets.tcp_in_segs", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_listen_drops", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_lost_retransmit", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_out_of_order", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_out_rsts", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    // The base of `counters.host.tcp_retrans`.
    row("counters.packets.tcp_out_segs", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_rcvq_drop", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_syn_retrans", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.tcp_timeouts", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.udp_in_csum_errors", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.udp_in_errors", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.udp_no_ports", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
    row("counters.packets.udp_sndbuf_errors", CHANGE, U::Count, SECS, PACKET, NONE, &SNMP),
];
