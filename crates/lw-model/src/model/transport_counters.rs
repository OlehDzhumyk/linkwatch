//! What the Linux kernel counts about the packets of this host (task 0683): IP, ICMP, UDP, TCP, the sockets, the
//! connection table and the TCP settings. Sums of all programs. No address, no port and no name of a program.
//!
//! How to read a value that is absent: docs/CONTRACTS.md, `counters.packets`.

use super::*;

/// The packet counters of the host, in each line of 10 s that a version with task 0683 read.
///
/// Each field is the count since the read before, except `tcp_curr_estab`. A field that is absent did not change,
/// if `not_seen` does not have its name. With its name in `not_seen` the change is not known: no such source, no
/// right to read it, or a lower value than before. In a line without `secs` each counter that was read is 0: the
/// comparison starts there. A system that is not Linux has no such group and no such name in any line: `reader_state` says
/// `not_built`.
///
/// The groups are flat in the record, so only this type has a TypeScript binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct PacketCounters {
    #[serde(flatten)]
    pub ip: IpCounters,
    #[serde(flatten)]
    pub icmp: IcmpCounters,
    #[serde(flatten)]
    pub udp: UdpCounters,
    #[serde(flatten)]
    pub tcp: TcpCounters,
    #[serde(flatten)]
    pub tcp_ext: TcpExtCounters,
}

/// IPv4 packets (`Ip` of `/proc/net/snmp`, `IpExt` of `/proc/net/netstat`). Absent: see [`PacketCounters`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
pub struct IpCounters {
    /// Good packets that this host dropped on arrival, for example without memory (`InDiscards`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_in_discards: Option<u64>,
    /// Good packets that this host dropped before it sent them (`OutDiscards`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_out_discards: Option<u64>,
    /// Packets that this host did not send, because it had no route (`OutNoRoutes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_out_no_routes: Option<u64>,
    /// Packets that arrived with a damaged or wrong header (`InHdrErrors`). On a host that forwards packets it also counts
    /// those whose time to live ended here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_in_hdr_errors: Option<u64>,
    /// Packets that arrived and had no route (`IpExt: InNoRoutes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_in_no_routes: Option<u64>,
    /// Packets that arrived with a wrong header checksum (`IpExt: InCsumErrors`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_in_csum_errors: Option<u64>,
    /// Packets that arrived with the congestion mark of a router on the way (`IpExt: InCEPkts`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_in_ce_pkts: Option<u64>,
    /// Multicast packets that arrived (`IpExt: InMcastPkts`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_in_mcast_pkts: Option<u64>,
    /// Broadcast packets that arrived (`IpExt: InBcastPkts`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_in_bcast_pkts: Option<u64>,
}

/// ICMP error messages of each type (`Icmp` of `/proc/net/snmp`). `out`: this host sent them. Absent: see
/// [`PacketCounters`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
pub struct IcmpCounters {
    /// "Destination unreachable" messages received (`InDestUnreachs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_in_dest_unreachs: Option<u64>,
    /// "Time exceeded" messages received (`InTimeExcds`). The path trace of linkwatch causes some.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_in_time_excds: Option<u64>,
    /// "Parameter problem" messages received (`InParmProbs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_in_param_probs: Option<u64>,
    /// "Source quench" messages received, an old type (`InSrcQuenchs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_in_src_quenchs: Option<u64>,
    /// "Redirect" messages received (`InRedirects`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_in_redirects: Option<u64>,
    /// "Destination unreachable" messages sent (`OutDestUnreachs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_out_dest_unreachs: Option<u64>,
    /// "Time exceeded" messages sent (`OutTimeExcds`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_out_time_excds: Option<u64>,
    /// "Parameter problem" messages sent (`OutParmProbs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_out_param_probs: Option<u64>,
    /// "Source quench" messages sent (`OutSrcQuenchs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_out_src_quenchs: Option<u64>,
    /// "Redirect" messages sent (`OutRedirects`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icmp_out_redirects: Option<u64>,
}

/// UDP datagrams over IPv4 (`Udp` of `/proc/net/snmp`). Absent: see [`PacketCounters`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
pub struct UdpCounters {
    /// Datagrams that arrived and were not given to a program (`InErrors`). It includes `host.udp_rcvbuf_errors` and
    /// `udp_in_csum_errors`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp_in_errors: Option<u64>,
    /// Datagrams that arrived for a port that no program had open (`NoPorts`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp_no_ports: Option<u64>,
    /// Datagrams that were not sent, because the send buffer or the memory was full (`SndbufErrors`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp_sndbuf_errors: Option<u64>,
    /// Datagrams that arrived with a wrong checksum (`InCsumErrors`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp_in_csum_errors: Option<u64>,
}

/// TCP segments and connections, IPv4 and IPv6 (`Tcp` of `/proc/net/snmp`). Absent: see [`PacketCounters`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
pub struct TcpCounters {
    /// Segments sent, without the repeated ones (`OutSegs`). Each segment counts, also when the kernel sent many as one
    /// large packet. The base for a share of `host.tcp_retrans`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_out_segs: Option<u64>,
    /// Packets with TCP that arrived, damaged ones also (`InSegs`). Not segments: the kernel counts after it joined
    /// segments that came together (GRO), so 1 can be many segments. `tcp_out_segs` counts segments: a share of the two is
    /// not a loss.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_in_segs: Option<u64>,
    /// Connections that ended before they were open (`AttemptFails`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_attempt_fails: Option<u64>,
    /// Connections that went directly from open to closed (`EstabResets`: from ESTABLISHED or CLOSE_WAIT to CLOSE). A reset
    /// does this, and also an end without a reset, for example after too many repeats without an answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_estab_resets: Option<u64>,
    /// Segments sent with a reset (`OutRsts`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_out_rsts: Option<u64>,
    /// Count of the connections that are open now (`CurrEstab`). A level, not a change: it is in each line, 0 also.
    /// Absent: not read, and its name is in `not_seen`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_curr_estab: Option<u64>,
}

/// More counters of TCP (`TcpExt` of `/proc/net/netstat`). Absent: see [`PacketCounters`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
pub struct TcpExtCounters {
    /// Times that the retransmission timer ended without an acknowledgement (`TCPTimeouts`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_timeouts: Option<u64>,
    /// First segments of a connection (SYN, or its answer) sent again (`TCPSynRetrans`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_syn_retrans: Option<u64>,
    /// Repeated segments that were lost too (`TCPLostRetransmit`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_lost_retransmit: Option<u64>,
    /// New connections that this host dropped, for example because the queue of the program was full (`ListenDrops`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_listen_drops: Option<u64>,
    /// Segments dropped, because the backlog of a socket was full (`TCPBacklogDrop`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_backlog_drop: Option<u64>,
    /// Segments dropped, because the receive queue of a socket was full (`TCPRcvQDrop`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_rcvq_drop: Option<u64>,
    /// Connections that this host ended after too many repeats without an answer (`TCPAbortOnTimeout`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_abort_on_timeout: Option<u64>,
    /// Connections that this host ended, because it had no memory for them (`TCPAbortOnMemory`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_abort_on_memory: Option<u64>,
    /// Segments that arrived out of order and waited in the queue (`TCPOFOQueue`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_out_of_order: Option<u64>,
}

/// The packets of one interface since the read before. The rule for an absent field is that of [`PacketCounters`],
/// with `<iface>:<field>` in `not_seen`. Another adapter with the same name: the change is not known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LinkPackets {
    /// Packets sent (`statistics/tx_packets`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_packets: Option<u64>,
    /// Multicast packets received (`statistics/multicast`). Many adapters count them themselves, so packets that
    /// did not reach this host can be in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_multicast: Option<u64>,
}

/// The IPv4 multicast groups of one interface now (`/proc/net/igmp`), read each 60 s. The groups are only counted:
/// an address of a group can show which program runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct IgmpLevel {
    /// Count of the groups that this host is in, on this interface.
    pub groups: u32,
    pub querier: IgmpQuerier,
}

/// The oldest IGMP version that a querier of the network used not long ago.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IgmpQuerier {
    V1,
    V2,
    /// Version 3, or no querier at all: the kernel gives the same word for both.
    V3,
    /// Another word of the kernel, or a value of a newer version.
    #[serde(other)]
    Other,
}

/// The sockets and the connection table of the host now. Levels, 0 also: the group is only in the line of a round
/// that read it (each 60 s). An absent field of the group was not read, and its name is in `not_seen`. The cause is in
/// `reader_state` for `sockstat` and `nf_conntrack_count` only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct SocketLevels {
    /// Sockets of all kinds in use (`sockets: used` of `/proc/net/sockstat`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sockets_used: Option<u64>,
    /// TCP sockets over IPv4 in use (`TCP: inuse`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_inuse: Option<u64>,
    /// TCP sockets that no program holds any more and that are not closed yet (`TCP: orphan`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_orphan: Option<u64>,
    /// TCP connections in the state TIME-WAIT (`TCP: tw`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_tw: Option<u64>,
    /// TCP sockets that have memory (`TCP: alloc`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_alloc: Option<u64>,
    /// Memory of the TCP buffers, in pages of the kernel (`TCP: mem`). Its limits: `tcp_settings.tcp_mem`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_mem_pages: Option<u64>,
    /// UDP sockets over IPv4 in use (`UDP: inuse`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp_inuse: Option<u64>,
    /// Memory of the UDP buffers, in pages of the kernel (`UDP: mem`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp_mem_pages: Option<u64>,
    /// TCP sockets over IPv6 in use (`/proc/net/sockstat6`). Absent also when IPv6 is not in the kernel. No cause is stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp6_inuse: Option<u64>,
    /// UDP sockets over IPv6 in use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp6_inuse: Option<u64>,
    /// Connections in the table of the firewall (`nf_conntrack_count`). Absent: the module is not loaded, or no
    /// right to read it. That is never 0 connections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conntrack_count: Option<u64>,
    /// The limit of that table (`nf_conntrack_max`). Absent: no cause is stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conntrack_max: Option<u64>,
}

/// The TCP settings of the host (`/proc/sys/net/ipv4/tcp_*`), read one time for each run of the reader. An absent
/// field was not read, and its name is in `not_seen` of that line; no cause is stored. No line of a run has the group: not
/// read, and `reader_state` says why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct TcpSettings {
    /// The congestion control of new connections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_congestion: Option<CongestionControl>,
    /// The ECN mode as the kernel has it: 0 off, 1 asked for and accepted, 2 only accepted; a new kernel has more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_ecn: Option<u64>,
    /// The receive buffer of a socket in bytes: smallest, first and largest size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_rmem: Option<[u64; 3]>,
    /// The send buffer of a socket in bytes: smallest, first and largest size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_wmem: Option<[u64; 3]>,
    /// The memory of all TCP sockets in pages of the kernel: no limit below the first, saving from the second, and
    /// the third is the most.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_mem: Option<[u64; 3]>,
}

/// A congestion control of Linux. A class, not the text of the kernel: a module can have any name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CongestionControl {
    Cubic,
    Bbr,
    Reno,
    Dctcp,
    Westwood,
    Htcp,
    Vegas,
    /// Another name, or a value of a newer version.
    #[serde(other)]
    Other,
}
