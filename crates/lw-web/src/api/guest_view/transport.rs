//! The guest rules of the packet counters, the sockets and the TCP settings (task 0683). A guest keeps each of them:
//! changes since the read before, levels of now and codes of the whole host. The record has no raw total, no address, no
//! port and no name of a program. The build stops here at a new field.

use crate::model::{
    IcmpCounters, IgmpLevel, IpCounters, LinkPackets, PacketCounters, SocketLevels, TcpCounters, TcpExtCounters, TcpSettings, UdpCounters,
};

pub(super) fn keep_packet_counters(p: &PacketCounters) {
    let PacketCounters { ip, icmp, udp, tcp, tcp_ext } = p;
    let IpCounters {
        ip_in_discards: _,
        ip_out_discards: _,
        ip_out_no_routes: _,
        ip_in_hdr_errors: _,
        ip_in_no_routes: _,
        ip_in_csum_errors: _,
        ip_in_ce_pkts: _,
        ip_in_mcast_pkts: _,
        ip_in_bcast_pkts: _,
    } = ip;
    let IcmpCounters {
        icmp_in_dest_unreachs: _,
        icmp_in_time_excds: _,
        icmp_in_param_probs: _,
        icmp_in_src_quenchs: _,
        icmp_in_redirects: _,
        icmp_out_dest_unreachs: _,
        icmp_out_time_excds: _,
        icmp_out_param_probs: _,
        icmp_out_src_quenchs: _,
        icmp_out_redirects: _,
    } = icmp;
    let UdpCounters { udp_in_errors: _, udp_no_ports: _, udp_sndbuf_errors: _, udp_in_csum_errors: _ } = udp;
    let TcpCounters { tcp_out_segs: _, tcp_in_segs: _, tcp_attempt_fails: _, tcp_estab_resets: _, tcp_out_rsts: _, tcp_curr_estab: _ } =
        tcp;
    let TcpExtCounters {
        tcp_timeouts: _,
        tcp_syn_retrans: _,
        tcp_lost_retransmit: _,
        tcp_listen_drops: _,
        tcp_backlog_drop: _,
        tcp_rcvq_drop: _,
        tcp_abort_on_timeout: _,
        tcp_abort_on_memory: _,
        tcp_out_of_order: _,
    } = tcp_ext;
}

/// The groups are a count: their addresses are never stored.
pub(super) fn keep_link_packets(p: Option<&LinkPackets>, i: Option<&IgmpLevel>) {
    if let Some(LinkPackets { tx_packets: _, rx_multicast: _ }) = p {}
    if let Some(IgmpLevel { groups: _, querier: _ }) = i {}
}

pub(super) fn keep_socket_levels(s: &SocketLevels) {
    let SocketLevels {
        sockets_used: _,
        tcp_inuse: _,
        tcp_orphan: _,
        tcp_tw: _,
        tcp_alloc: _,
        tcp_mem_pages: _,
        udp_inuse: _,
        udp_mem_pages: _,
        tcp6_inuse: _,
        udp6_inuse: _,
        conntrack_count: _,
        conntrack_max: _,
    } = s;
}

pub(super) fn keep_tcp_settings(s: &TcpSettings) {
    let TcpSettings { tcp_congestion: _, tcp_ecn: _, tcp_rmem: _, tcp_wmem: _, tcp_mem: _ } = s;
}
