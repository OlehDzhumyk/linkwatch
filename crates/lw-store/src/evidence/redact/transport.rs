//! The bundle rules of the packet counters, the sockets and the TCP settings (task 0683): counts, levels and codes of
//! the whole host. No address, port or name of a program is in the record, so each field is copied.

use super::Obj;
use crate::model::{
    IcmpCounters, IgmpLevel, IpCounters, LinkPackets, PacketCounters, SocketLevels, TcpCounters, TcpExtCounters, TcpSettings, UdpCounters,
};
use serde_json::Value;

pub(super) fn packet_counters(p: &PacketCounters) -> Value {
    let PacketCounters { ip, icmp, udp, tcp, tcp_ext } = p;
    // The groups are flat in the stored line, and here too.
    let o = ip_part(Obj::part(), ip);
    let o = icmp_part(o, icmp);
    let o = udp_part(o, udp);
    let o = tcp_part(o, tcp);
    tcp_ext_part(o, tcp_ext).done()
}

fn ip_part(o: Obj, c: &IpCounters) -> Obj {
    let IpCounters {
        ip_in_discards,
        ip_out_discards,
        ip_out_no_routes,
        ip_in_hdr_errors,
        ip_in_no_routes,
        ip_in_csum_errors,
        ip_in_ce_pkts,
        ip_in_mcast_pkts,
        ip_in_bcast_pkts,
    } = c;
    o.put("ip_in_discards", ip_in_discards)
        .put("ip_out_discards", ip_out_discards)
        .put("ip_out_no_routes", ip_out_no_routes)
        .put("ip_in_hdr_errors", ip_in_hdr_errors)
        .put("ip_in_no_routes", ip_in_no_routes)
        .put("ip_in_csum_errors", ip_in_csum_errors)
        .put("ip_in_ce_pkts", ip_in_ce_pkts)
        .put("ip_in_mcast_pkts", ip_in_mcast_pkts)
        .put("ip_in_bcast_pkts", ip_in_bcast_pkts)
}

fn icmp_part(o: Obj, c: &IcmpCounters) -> Obj {
    let IcmpCounters {
        icmp_in_dest_unreachs,
        icmp_in_time_excds,
        icmp_in_param_probs,
        icmp_in_src_quenchs,
        icmp_in_redirects,
        icmp_out_dest_unreachs,
        icmp_out_time_excds,
        icmp_out_param_probs,
        icmp_out_src_quenchs,
        icmp_out_redirects,
    } = c;
    o.put("icmp_in_dest_unreachs", icmp_in_dest_unreachs)
        .put("icmp_in_time_excds", icmp_in_time_excds)
        .put("icmp_in_param_probs", icmp_in_param_probs)
        .put("icmp_in_src_quenchs", icmp_in_src_quenchs)
        .put("icmp_in_redirects", icmp_in_redirects)
        .put("icmp_out_dest_unreachs", icmp_out_dest_unreachs)
        .put("icmp_out_time_excds", icmp_out_time_excds)
        .put("icmp_out_param_probs", icmp_out_param_probs)
        .put("icmp_out_src_quenchs", icmp_out_src_quenchs)
        .put("icmp_out_redirects", icmp_out_redirects)
}

fn udp_part(o: Obj, c: &UdpCounters) -> Obj {
    let UdpCounters { udp_in_errors, udp_no_ports, udp_sndbuf_errors, udp_in_csum_errors } = c;
    o.put("udp_in_errors", udp_in_errors)
        .put("udp_no_ports", udp_no_ports)
        .put("udp_sndbuf_errors", udp_sndbuf_errors)
        .put("udp_in_csum_errors", udp_in_csum_errors)
}

fn tcp_part(o: Obj, c: &TcpCounters) -> Obj {
    let TcpCounters { tcp_out_segs, tcp_in_segs, tcp_attempt_fails, tcp_estab_resets, tcp_out_rsts, tcp_curr_estab } = c;
    o.put("tcp_out_segs", tcp_out_segs)
        .put("tcp_in_segs", tcp_in_segs)
        .put("tcp_attempt_fails", tcp_attempt_fails)
        .put("tcp_estab_resets", tcp_estab_resets)
        .put("tcp_out_rsts", tcp_out_rsts)
        .put("tcp_curr_estab", tcp_curr_estab)
}

fn tcp_ext_part(o: Obj, c: &TcpExtCounters) -> Obj {
    let TcpExtCounters {
        tcp_timeouts,
        tcp_syn_retrans,
        tcp_lost_retransmit,
        tcp_listen_drops,
        tcp_backlog_drop,
        tcp_rcvq_drop,
        tcp_abort_on_timeout,
        tcp_abort_on_memory,
        tcp_out_of_order,
    } = c;
    o.put("tcp_timeouts", tcp_timeouts)
        .put("tcp_syn_retrans", tcp_syn_retrans)
        .put("tcp_lost_retransmit", tcp_lost_retransmit)
        .put("tcp_listen_drops", tcp_listen_drops)
        .put("tcp_backlog_drop", tcp_backlog_drop)
        .put("tcp_rcvq_drop", tcp_rcvq_drop)
        .put("tcp_abort_on_timeout", tcp_abort_on_timeout)
        .put("tcp_abort_on_memory", tcp_abort_on_memory)
        .put("tcp_out_of_order", tcp_out_of_order)
}

pub(super) fn link_packets(p: &LinkPackets) -> Value {
    let LinkPackets { tx_packets, rx_multicast } = p;
    Obj::part().put("tx_packets", tx_packets).put("rx_multicast", rx_multicast).done()
}

/// A count and a version: no group address is stored.
pub(super) fn igmp_level(l: &IgmpLevel) -> Value {
    let IgmpLevel { groups, querier } = l;
    Obj::part().put("groups", groups).put("querier", querier).done()
}

pub(super) fn socket_levels(s: &SocketLevels) -> Value {
    let SocketLevels {
        sockets_used,
        tcp_inuse,
        tcp_orphan,
        tcp_tw,
        tcp_alloc,
        tcp_mem_pages,
        udp_inuse,
        udp_mem_pages,
        tcp6_inuse,
        udp6_inuse,
        conntrack_count,
        conntrack_max,
    } = s;
    Obj::part()
        .put("sockets_used", sockets_used)
        .put("tcp_inuse", tcp_inuse)
        .put("tcp_orphan", tcp_orphan)
        .put("tcp_tw", tcp_tw)
        .put("tcp_alloc", tcp_alloc)
        .put("tcp_mem_pages", tcp_mem_pages)
        .put("udp_inuse", udp_inuse)
        .put("udp_mem_pages", udp_mem_pages)
        .put("tcp6_inuse", tcp6_inuse)
        .put("udp6_inuse", udp6_inuse)
        .put("conntrack_count", conntrack_count)
        .put("conntrack_max", conntrack_max)
        .done()
}

pub(super) fn tcp_settings_part(s: &TcpSettings) -> Value {
    let TcpSettings { tcp_congestion, tcp_ecn, tcp_rmem, tcp_wmem, tcp_mem } = s;
    Obj::part()
        .put("tcp_congestion", tcp_congestion)
        .put("tcp_ecn", tcp_ecn)
        .put("tcp_rmem", tcp_rmem)
        .put("tcp_wmem", tcp_wmem)
        .put("tcp_mem", tcp_mem)
        .done()
}
