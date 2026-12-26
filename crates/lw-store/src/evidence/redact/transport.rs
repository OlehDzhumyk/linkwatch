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
    put_each!(
        o,
        c,
        IpCounters {
            ip_in_discards,
            ip_out_discards,
            ip_out_no_routes,
            ip_in_hdr_errors,
            ip_in_no_routes,
            ip_in_csum_errors,
            ip_in_ce_pkts,
            ip_in_mcast_pkts,
            ip_in_bcast_pkts,
        }
    )
}

fn icmp_part(o: Obj, c: &IcmpCounters) -> Obj {
    put_each!(
        o,
        c,
        IcmpCounters {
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
        }
    )
}

fn udp_part(o: Obj, c: &UdpCounters) -> Obj {
    put_each!(o, c, UdpCounters { udp_in_errors, udp_no_ports, udp_sndbuf_errors, udp_in_csum_errors })
}

fn tcp_part(o: Obj, c: &TcpCounters) -> Obj {
    put_each!(o, c, TcpCounters { tcp_out_segs, tcp_in_segs, tcp_attempt_fails, tcp_estab_resets, tcp_out_rsts, tcp_curr_estab })
}

fn tcp_ext_part(o: Obj, c: &TcpExtCounters) -> Obj {
    put_each!(
        o,
        c,
        TcpExtCounters {
            tcp_timeouts,
            tcp_syn_retrans,
            tcp_lost_retransmit,
            tcp_listen_drops,
            tcp_backlog_drop,
            tcp_rcvq_drop,
            tcp_abort_on_timeout,
            tcp_abort_on_memory,
            tcp_out_of_order,
        }
    )
}

pub(super) fn link_packets(p: &LinkPackets) -> Value {
    put_each!(Obj::part(), p, LinkPackets { tx_packets, rx_multicast }).done()
}

/// A count and a version: no group address is stored.
pub(super) fn igmp_level(l: &IgmpLevel) -> Value {
    put_each!(Obj::part(), l, IgmpLevel { groups, querier }).done()
}

pub(super) fn socket_levels(s: &SocketLevels) -> Value {
    put_each!(
        Obj::part(),
        s,
        SocketLevels {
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
        }
    )
    .done()
}

pub(super) fn tcp_settings_part(s: &TcpSettings) -> Value {
    put_each!(Obj::part(), s, TcpSettings { tcp_congestion, tcp_ecn, tcp_rmem, tcp_wmem, tcp_mem }).done()
}
