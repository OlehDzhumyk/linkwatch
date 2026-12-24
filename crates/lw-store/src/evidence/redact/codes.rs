//! The `not_seen` list of a counters line as codes (task 0751). The record holds texts, so only
//! the words of this list go into a bundle.

/// The sources that a counters read can miss: the texts of `lw-sense` (`run_counters.rs`,
/// `sentinels.rs`) and of the counters task of `lw-run` (`read_timeout`). A new source goes into
/// this list too; without that a bundle shows it as `other`.
const SOURCES: [&str; 28] = [
    "carrier_changes",
    "rx_errors",
    "tx_errors",
    "rx_dropped",
    "tx_dropped",
    "rx_crc_errors",
    "speed_mbps",
    "duplex",
    "pcie_errors",
    "icmp_in_errors",
    "tcp_retrans",
    "udp_rcvbuf_errors",
    "oom_kills",
    "swap_in",
    "swap_out",
    "cpu_stall_us",
    "io_stall_us",
    "memory_stall_us",
    "softnet_dropped",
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
