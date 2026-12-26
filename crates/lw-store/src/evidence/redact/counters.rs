//! The bundle rules of a counters line: the links and the host. The groups of the packets and the
//! sockets are in `transport.rs`, the groups of what the host did in `cpu.rs`.

use super::cpu::{cpu_counters, link_interrupts, own_counters, system_levels};
use super::transport::{igmp_level, link_packets, packet_counters, socket_levels, tcp_settings_part};
use super::{Obj, codes};
use crate::model::{HostCounters, LinkCounters, RunCounters, TxWatchdog};
use chrono::{DateTime, Utc};
use serde_json::Value;

pub(super) fn counters(ts: DateTime<Utc>, c: &RunCounters) -> Value {
    let RunCounters {
        secs,
        links,
        host,
        packets,
        cpu,
        own,
        sockets,
        tcp_settings,
        system,
        virtual_machine,
        echo_wrong_token,
        echo_late_unwatched,
        not_seen,
    } = c;
    let ifaces: Vec<&str> = links.iter().map(|l| l.iface.as_str()).collect();
    let not_seen: Vec<String> = not_seen.iter().map(|text| codes::not_seen(text, &ifaces)).collect();
    let links: Vec<Value> = links.iter().map(link_counters).collect();
    Obj::new(ts, "counters")
        .put("secs", secs)
        .put("links", links)
        .put("host", host_counters(host))
        // Absent: not read. An empty group says that it was read and that no counter changed (task 0683).
        .put("packets", packets.as_deref().map(packet_counters))
        .put("cpu", cpu.as_deref().map(cpu_counters))
        .put("own", own.as_deref().map(own_counters))
        // Absent: not due in this round, or not read.
        .put("sockets", sockets.as_deref().map(socket_levels))
        .put("tcp_settings", tcp_settings.as_deref().map(tcp_settings_part))
        .put("system", system.as_deref().map(system_levels))
        .put("virtual_machine", virtual_machine)
        .put("echo_wrong_token", echo_wrong_token)
        .put("echo_late_unwatched", echo_late_unwatched)
        // The sources that this read could not see, as codes. Absent: each source was seen. In a
        // bundle from an older version: not known.
        .put("not_seen", (!not_seen.is_empty()).then_some(not_seen))
        .done()
}

fn link_counters(l: &LinkCounters) -> Value {
    let LinkCounters {
        iface,
        carrier_changes,
        rx_errors,
        tx_errors,
        rx_dropped,
        tx_dropped,
        rx_crc_errors,
        speed_mbps,
        duplex: _, // a text of the kernel, not a code of ours
        tx_watchdog,
        packets,
        igmp,
        interrupts,
    } = l;
    Obj::part()
        .put("iface", iface)
        .put("carrier_changes", carrier_changes)
        .put("rx_errors", rx_errors)
        .put("tx_errors", tx_errors)
        .put("rx_dropped", rx_dropped)
        .put("tx_dropped", tx_dropped)
        .put("rx_crc_errors", rx_crc_errors)
        .put("speed_mbps", speed_mbps)
        .put("tx_watchdog", tx_watchdog.as_ref().map(tx_watchdog_part))
        .put("packets", packets.as_ref().map(link_packets))
        .put("igmp", igmp.as_ref().map(igmp_level))
        .put("interrupts", interrupts.as_ref().map(link_interrupts))
        .done()
}

/// The growth and its limits (task 0650). An unknown meaning or cause is `other`, a code of ours too.
fn tx_watchdog_part(w: &TxWatchdog) -> Value {
    let TxWatchdog {
        queues,
        total: _, // a raw total, as for the router (docs/CONTRACTS.md)
        grew,
        why,
        meaning,
    } = w;
    Obj::part().put("queues", queues).put("grew", grew).put("why", why).put("meaning", meaning).done()
}

fn host_counters(h: &HostCounters) -> Value {
    let HostCounters {
        icmp_in_errors,
        tcp_retrans,
        udp_rcvbuf_errors,
        icmp6_in_errors,
        udp6_in_errors,
        udp6_rcvbuf_errors,
        ip6_in_discards,
        ip6_out_discards,
        ip6_out_no_routes,
        softnet_dropped,
        oom_kills,
        swap_in,
        swap_out,
        cpu_stall_us,
        io_stall_us,
        memory_stall_us,
        softnet_time_squeeze,
        cpu_full_stall_us,
        io_full_stall_us,
        memory_full_stall_us,
        // Lists with texts of the kernel; no reader of a bundle asked for them yet.
        rfkill: _,
        power_supplies: _,
        pcie_errors: _,
        cpu_khz,
        cpu_max_khz,
        core_throttles,
        package_throttles,
        tunnel_up,
        vpn_active,
        trace_dropped,
    } = h;
    Obj::part()
        .put("icmp_in_errors", icmp_in_errors)
        .put("tcp_retrans", tcp_retrans)
        .put("udp_rcvbuf_errors", udp_rcvbuf_errors)
        .put("icmp6_in_errors", icmp6_in_errors)
        .put("udp6_in_errors", udp6_in_errors)
        .put("udp6_rcvbuf_errors", udp6_rcvbuf_errors)
        .put("ip6_in_discards", ip6_in_discards)
        .put("ip6_out_discards", ip6_out_discards)
        .put("ip6_out_no_routes", ip6_out_no_routes)
        .put("softnet_dropped", softnet_dropped)
        .put("oom_kills", oom_kills)
        .put("swap_in", swap_in)
        .put("swap_out", swap_out)
        .put("cpu_stall_us", cpu_stall_us)
        .put("io_stall_us", io_stall_us)
        .put("memory_stall_us", memory_stall_us)
        .put("softnet_time_squeeze", softnet_time_squeeze)
        .put("cpu_full_stall_us", cpu_full_stall_us)
        .put("io_full_stall_us", io_full_stall_us)
        .put("memory_full_stall_us", memory_full_stall_us)
        .put("cpu_khz", cpu_khz)
        .put("cpu_max_khz", cpu_max_khz)
        .put("core_throttles", core_throttles)
        .put("package_throttles", package_throttles)
        .put("tunnel_up", tunnel_up)
        .put("vpn_active", vpn_active)
        .put("trace_dropped", trace_dropped)
        .done()
}
