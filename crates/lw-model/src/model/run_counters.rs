//! The link and host counters of one read during the run (task 0422).
//!
//! A counter is the change since the read before. `None` is unknown (first read, source not read,
//! counter went down), never 0. `packets` and the groups of task 0684 have another rule: an absent counter did not change, if
//! `not_seen` does not have its name ([`PacketCounters`], [`LinkPackets`]).

use super::*;

/// One read of the counters, as it is stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct RunCounters {
    /// Seconds that the changes cover. None: the first read of the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secs: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub links: Vec<LinkCounters>,
    #[serde(default)]
    pub host: HostCounters,
    /// The packet counters of the host (task 0683). Absent: not read (an older version, `read_timeout`, or a system that is
    /// not Linux).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packets: Option<Box<PacketCounters>>,
    /// The work of the CPUs of this host (task 0684). Absent: not read, as `packets`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu: Option<Box<CpuCounters>>,
    /// The load of linkwatch itself (task 0684). Absent: not read, as `packets`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Box<OwnCounters>>,
    /// The sockets and the connection table now. Absent: not due in this round (each 60 s), or not read as `packets`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sockets: Option<Box<SocketLevels>>,
    /// The TCP settings. Only in one line of a run; absent in the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_settings: Option<Box<TcpSettings>>,
    /// The clock rule, swap and the disk with the session (task 0684). Absent as `sockets`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<Box<SystemLevels>>,
    /// The processor says that this system runs in a virtual machine (the flag `hypervisor` of `/proc/cpuinfo`, task 0684).
    /// Only in one line of a run, the first in nearly each run. Absent in all lines: not known. An ARM processor has no such
    /// flag, so there the name is in `not_seen`: that is not "no".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub virtual_machine: Option<bool>,
    /// Echo answers that reached one of our probe sockets and were not the answer to its echo (another sequence number or
    /// token), of all echo probes of this program since the line before (task 0668). Each one was ignored, so it changed
    /// no result. Absent: none, or an older version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo_wrong_token: Option<u64>,
    /// Echoes of the tick without an answer in time whose late answer nobody waited for, since the line before: 64 sockets
    /// of this program waited already (task 0668). For these, no `late_reply` says nothing. Absent: none, or an older version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo_late_unwatched: Option<u64>,
    /// The sources that this read did not see: no file, no permission, not Linux. `<source>` for
    /// the host, `<iface>:<source>` for a path. Not seen is unknown, never good. For the counters of
    /// `packets`, `cpu`, `own` and `system` also: the source was read, but its change is not known (a lower value than before, or
    /// no value at the read before). A system that is not Linux does not name the sources of `packets`, `cpu`, `own`,
    /// `sockets`, `igmp`, `system`, `virtual_machine` and `tcp_settings` here: `reader_state` says `not_built` one time for the run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub not_seen: Vec<String>,
}

/// The counters of one monitored interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LinkCounters {
    pub iface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrier_changes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_errors: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_errors: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_dropped: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_dropped: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_crc_errors: Option<u64>,
    /// Negotiated link speed now (not a change). Wi-Fi and a port without carrier give none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_mbps: Option<u32>,
    /// Duplex now, as the kernel names it (`full`, `half`, `unknown`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplex: Option<String>,
    /// The transmit watchdog of the kernel (task 0650). Absent: not read, no such source, or an older version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_watchdog: Option<TxWatchdog>,
    /// Packets of the interface (task 0683). Absent: not read (an older version, or no such interface now).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packets: Option<LinkPackets>,
    /// The multicast groups now. Absent: not due in this round (each 60 s). Not read in a round that was due:
    /// `<iface>:igmp` is in `not_seen`, for example for an interface without IPv4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub igmp: Option<IgmpLevel>,
    /// The interrupts of the adapter (task 0684). Absent: not read, as `packets`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interrupts: Option<LinkInterrupts>,
}

/// The counters of the measuring host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct HostCounters {
    /// ICMP messages that arrived damaged (`Icmp: InErrors`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_in_errors: Option<u64>,
    /// TCP segments sent again (`Tcp: RetransSegs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_retrans: Option<u64>,
    /// UDP datagrams dropped for a full socket buffer (`Udp: RcvbufErrors`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp_rcvbuf_errors: Option<u64>,
    /// ICMPv6 messages that arrived damaged (`Icmp6InErrors` of `/proc/net/snmp6`, task 0677). For this and the next five
    /// counts, absent is: not read (IPv6 is not in this kernel, or it was turned off at boot), the first read, or a lower value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp6_in_errors: Option<u64>,
    /// UDP datagrams over IPv6 that arrived and were not given to a program (`Udp6InErrors`). It includes
    /// `udp6_rcvbuf_errors`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp6_in_errors: Option<u64>,
    /// UDP datagrams over IPv6 dropped for a full socket buffer (`Udp6RcvbufErrors`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp6_rcvbuf_errors: Option<u64>,
    /// Good IPv6 packets that this host dropped on arrival, for example without memory (`Ip6InDiscards`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip6_in_discards: Option<u64>,
    /// Good IPv6 packets that this host dropped before it sent them (`Ip6OutDiscards`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip6_out_discards: Option<u64>,
    /// IPv6 packets that this host did not send, because it had no route (`Ip6OutNoRoutes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip6_out_no_routes: Option<u64>,
    /// Packets that the receive backlog of a CPU dropped (`softnet_stat`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub softnet_dropped: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oom_kills: Option<u64>,
    /// Pages swapped in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_in: Option<u64>,
    /// Pages swapped out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_out: Option<u64>,
    /// Microseconds in which some task waited for a CPU (PSI `some total`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_stall_us: Option<u64>,
    /// Microseconds in which some task waited for IO.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub io_stall_us: Option<u64>,
    /// Microseconds in which some task waited for memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_stall_us: Option<u64>,
    /// Times that a CPU stopped its receive work with packets left, because its packet budget or its time was used up
    /// (`time_squeeze` of `softnet_stat`, all CPUs, task 0677). The packets waited; they are not lost. Absent: not read,
    /// the first read, or another set of CPUs than at the read before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub softnet_time_squeeze: Option<u64>,
    /// Microseconds in which all tasks that were not idle waited for a CPU at once (PSI `full total`, task 0677). Linux
    /// does not define this value for a whole host: since 5.13 it gives 0 always, so 0 says nothing. Absent: not read
    /// (a kernel without the line), or the first read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_full_stall_us: Option<u64>,
    /// Microseconds in which all tasks that were not idle waited for IO at once. Absent: not read, or the first read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub io_full_stall_us: Option<u64>,
    /// Microseconds in which all tasks that were not idle waited for memory at once. Absent: not read, or the first read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_full_stall_us: Option<u64>,
    // Task 0424. The next fields are states at the read, except where they say "since the read
    // before". None: not read (the source is in `not_seen`), or it does not apply to this host.
    /// None also on a host without a radio switch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rfkill: Option<Vec<RfkillRadio>>,
    /// None also on a host without a power supply entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_supplies: Option<Vec<PowerSupply>>,
    /// The highest current clock of one CPU.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_khz: Option<u64>,
    /// The highest clock that the power profile and the cooling allow now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_max_khz: Option<u64>,
    /// Core thermal throttle events since the read before, of the CPU that had the most.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_throttles: Option<u64>,
    /// The same for the whole processor package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_throttles: Option<u64>,
    /// A VPN or tunnel interface that is not monitored is up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tunnel_up: Option<bool>,
    /// The kernel sends traffic to the internet through such a tunnel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vpn_active: Option<bool>,
    /// In the read of each 60 s only. None also without a PCIe network card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pcie_errors: Option<Vec<PcieErrors>>,
    /// Path trace requests (task 0226, spec §2.5) that the full trace queue dropped since the read
    /// before (review 0226 f4). None: none dropped, or a version before task 0483; a line has it
    /// only when the count is above 0. Not in the web API.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub trace_dropped: Option<u64>,
}
