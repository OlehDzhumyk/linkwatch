//! The guest rules of a counters line: the links and the host. The groups of the packets and the
//! sockets are in `transport.rs`, the groups of what the host did in `cpu.rs`.

use super::cpu::{keep_cpu_counters, keep_link_interrupts, keep_own_counters, strip_system_levels};
use super::holds_private;
use super::transport::{keep_link_packets, keep_packet_counters, keep_socket_levels, keep_tcp_settings};
use crate::model::{HostCounters, LinkCounters, PcieErrors, PowerSupply, RfkillRadio, RunCounters, TxWatchdog};

/// The changes stay, a raw total goes. `not_seen` is a list of free texts: an entry that holds an address goes.
pub(super) fn strip_counters(c: &mut RunCounters) {
    let RunCounters {
        secs: _,
        links,
        host,
        packets,
        cpu,
        own,
        sockets,
        tcp_settings,
        system,
        virtual_machine: _,
        echo_wrong_token: _,
        echo_late_unwatched: _,
        not_seen,
    } = c;
    for LinkCounters {
        iface: _,
        carrier_changes: _,
        rx_errors: _,
        tx_errors: _,
        rx_dropped: _,
        tx_dropped: _,
        rx_crc_errors: _,
        speed_mbps: _,
        duplex: _,
        tx_watchdog,
        packets,
        igmp,
        interrupts,
    } in links
    {
        if let Some(TxWatchdog { queues: _, total, grew: _, why: _, meaning: _ }) = tx_watchdog {
            *total = None; // a raw total, as for the router
        }
        keep_link_packets(packets.as_ref(), igmp.as_ref());
        keep_link_interrupts(interrupts.as_ref());
    }
    keep_host_counters(host);
    if let Some(p) = packets {
        keep_packet_counters(p);
    }
    if let Some(c) = cpu {
        keep_cpu_counters(c);
    }
    if let Some(o) = own {
        keep_own_counters(o);
    }
    if let Some(s) = sockets {
        keep_socket_levels(s);
    }
    if let Some(s) = tcp_settings {
        keep_tcp_settings(s);
    }
    if let Some(s) = system {
        strip_system_levels(s);
    }
    not_seen.retain(|source| !holds_private(source));
}

/// As stored: counts and states of this host, and the names that the kernel gives to kinds of
/// radios and power supplies. No serial number and no address is in them.
fn keep_host_counters(h: &HostCounters) {
    let HostCounters {
        rfkill,
        power_supplies,
        pcie_errors,
        icmp_in_errors: _,
        tcp_retrans: _,
        udp_rcvbuf_errors: _,
        icmp6_in_errors: _,
        udp6_in_errors: _,
        udp6_rcvbuf_errors: _,
        ip6_in_discards: _,
        ip6_out_discards: _,
        ip6_out_no_routes: _,
        softnet_dropped: _,
        oom_kills: _,
        swap_in: _,
        swap_out: _,
        cpu_stall_us: _,
        io_stall_us: _,
        memory_stall_us: _,
        softnet_time_squeeze: _,
        cpu_full_stall_us: _,
        io_full_stall_us: _,
        memory_full_stall_us: _,
        cpu_khz: _,
        cpu_max_khz: _,
        core_throttles: _,
        package_throttles: _,
        tunnel_up: _,
        vpn_active: _,
        trace_dropped: _,
    } = h;
    for RfkillRadio { kind: _, soft: _, hard: _ } in rfkill.iter().flatten() {}
    for PowerSupply { kind: _, online: _, status: _ } in power_supplies.iter().flatten() {}
    for PcieErrors { iface: _, correctable: _, nonfatal: _, fatal: _ } in pcie_errors.iter().flatten() {}
}
