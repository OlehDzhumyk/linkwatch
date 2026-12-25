//! The texts of a record that a bundle holds as codes: the `not_seen` sources of a counters line
//! (task 0751) and the `error` of a trace or a Path MTU probe (task 0598). The record holds texts,
//! so only the words of these lists go into a bundle; any other text is `other`.
//!
//! The words are written in crates that lw-store may not import, so no test compares the lists with
//! them: add a new word here by hand.

/// The sources that a counters read can miss: the texts of `lw-sense` (`run_counters.rs`,
/// `run_counters/`, `sentinels.rs`, `tx_watchdog.rs`) and of the counters task of `lw-run` (`read_timeout`). A new source goes into
/// this list too; without that a bundle shows it as `other`.
const SOURCES: [&str; 107] = [
    "carrier_changes",
    "rx_errors",
    "tx_errors",
    "rx_dropped",
    "tx_dropped",
    "rx_crc_errors",
    "speed_mbps",
    "duplex",
    "tx_watchdog",
    "pcie_errors",
    "icmp_in_errors",
    "tcp_retrans",
    "udp_rcvbuf_errors",
    "icmp6_in_errors",
    "udp6_in_errors",
    "udp6_rcvbuf_errors",
    "ip6_in_discards",
    "ip6_out_discards",
    "ip6_out_no_routes",
    "oom_kills",
    "swap_in",
    "swap_out",
    "cpu_stall_us",
    "io_stall_us",
    "memory_stall_us",
    "softnet_dropped",
    "softnet_time_squeeze",
    "cpu_full_stall_us",
    "io_full_stall_us",
    "memory_full_stall_us",
    "rfkill",
    "power_supply",
    "cpu_khz",
    "cpu_max_khz",
    "core_throttles",
    "package_throttles",
    "tunnel_up",
    "vpn_active",
    "read_timeout",
    // Task 0683.
    "ip_in_discards",
    "ip_out_discards",
    "ip_out_no_routes",
    "ip_in_hdr_errors",
    "ip_in_no_routes",
    "ip_in_csum_errors",
    "ip_in_ce_pkts",
    "ip_in_mcast_pkts",
    "ip_in_bcast_pkts",
    "icmp_in_dest_unreachs",
    "icmp_in_time_excds",
    "icmp_in_param_probs",
    "icmp_in_src_quenchs",
    "icmp_in_redirects",
    "icmp_out_dest_unreachs",
    "icmp_out_time_excds",
    "icmp_out_param_probs",
    "icmp_out_src_quenchs",
    "icmp_out_redirects",
    "udp_in_errors",
    "udp_no_ports",
    "udp_sndbuf_errors",
    "udp_in_csum_errors",
    "tcp_out_segs",
    "tcp_in_segs",
    "tcp_attempt_fails",
    "tcp_estab_resets",
    "tcp_out_rsts",
    "tcp_curr_estab",
    "tcp_timeouts",
    "tcp_syn_retrans",
    "tcp_lost_retransmit",
    "tcp_listen_drops",
    "tcp_backlog_drop",
    "tcp_rcvq_drop",
    "tcp_abort_on_timeout",
    "tcp_abort_on_memory",
    "tcp_out_of_order",
    "tx_packets",
    "rx_multicast",
    "igmp",
    "sockets_used",
    "tcp_inuse",
    "tcp_orphan",
    "tcp_tw",
    "tcp_alloc",
    "tcp_mem_pages",
    "udp_inuse",
    "udp_mem_pages",
    "tcp6_inuse",
    "udp6_inuse",
    "conntrack_count",
    "conntrack_max",
    "tcp_congestion",
    "tcp_ecn",
    "tcp_rmem",
    "tcp_wmem",
    "tcp_mem",
    // Task 0684.
    "cpu_busiest_pct",
    "cpu_irq_pct",
    "cpu_softirq_pct",
    "cpu_iowait_pct",
    "cpu_steal_pct",
    "procs_running",
    "procs_blocked",
    "net_softirqs",
    "irq_stall_us",
    "interrupts",
];

/// A text of `not_seen` as `<source>`, `<iface>:<source>` or `<iface>` (the interface was not
/// there); `ifaces` are the interfaces of the same line. Any other text is `other`.
pub(super) fn not_seen(text: &str, ifaces: &[&str]) -> String {
    let source_known = |s: &str| SOURCES.contains(&s);
    let known = match text.rsplit_once(':') {
        Some((iface, source)) if ifaces.contains(&iface) => source_known(source),
        _ => source_known(text) || ifaces.contains(&text),
    };
    if known { text.to_string() } else { "other".to_string() }
}

/// The socket error codes that a trace or a Path MTU probe can store (lw-sense: `probe::err_code`,
/// `probe::icmp::echo_detailed`, `probe::trace`). A code that is new there is `other` in a bundle
/// until it is in this list.
const PROBE_ERRORS: [&str; 13] = [
    "timeout",
    "unreachable",
    "net_down",
    "no_device",
    "permission",
    "refused",
    "no_addr",
    "fd_limit",
    "bind_failed",
    "socket_failed",
    "send_failed",
    "recv_failed",
    "emsgsize",
];

/// The `error` of a stored line is text: a bundle holds it only when it is a known code word.
pub(super) fn probe_error(code: &str) -> &'static str {
    PROBE_ERRORS.into_iter().find(|c| *c == code).unwrap_or("other")
}
