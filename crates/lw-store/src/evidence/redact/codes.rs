//! The texts of a record that a bundle holds as codes: the `not_seen` sources of a counters line
//! (task 0751) and the `error` of a trace or a Path MTU probe (task 0598). The record holds texts,
//! so only the words of these lists go into a bundle; any other text is `other`.
//!
//! The words are written in crates that lw-store may not import, so no test compares the lists with
//! them: add a new word here by hand.

/// The sources that a counters read can miss: the texts of `lw-sense` (`run_counters.rs`,
/// `sentinels.rs`, `tx_watchdog.rs`) and of the counters task of `lw-run` (`read_timeout`). A new source goes into
/// this list too; without that a bundle shows it as `other`.
const SOURCES: [&str; 39] = [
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
