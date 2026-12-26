//! The sample of the `run_counters` record with every field set. No literal here has `..`.

use super::text;
use crate::model::*;

/// A literal with each field set to 1: a new field does not compile until it is here.
macro_rules! ones {
    ($group:ident: $($field:ident)+) => { $group { $($field: Some(1)),+ } };
}

pub(super) fn counters() -> RunCounters {
    RunCounters {
        secs: Some(10.0),
        links: vec![link()],
        host: host(),
        packets: Some(Box::new(packets())),
        cpu: Some(Box::new(cpu())),
        own: Some(Box::new(ones![OwnCounters: own_cpu_ms own_cpu_wait_us own_forced_switches own_rss_kb])),
        sockets: Some(Box::new(sockets())),
        tcp_settings: Some(Box::new(tcp_settings())),
        system: Some(Box::new(system())),
        virtual_machine: Some(true),
        echo_wrong_token: Some(1),
        echo_late_unwatched: Some(1),
        not_seen: vec![text()],
    }
}

fn link() -> LinkCounters {
    LinkCounters {
        iface: text(),
        carrier_changes: Some(1),
        rx_errors: Some(1),
        tx_errors: Some(1),
        rx_dropped: Some(1),
        tx_dropped: Some(1),
        rx_crc_errors: Some(1),
        speed_mbps: Some(1000),
        duplex: Some(text()),
        tx_watchdog: Some(TxWatchdog {
            queues: 1,
            total: Some(1),
            grew: Some(1),
            why: Some(WatchdogWhy::QueuesChanged),
            meaning: WatchdogMeaning::Counts,
        }),
        packets: Some(LinkPackets { tx_packets: Some(1), rx_multicast: Some(1) }),
        igmp: Some(IgmpLevel { groups: 1, querier: IgmpQuerier::V2 }),
        interrupts: Some(LinkInterrupts { count: Some(1), busiest_cpu: Some(1), busiest_pct: Some(1.0) }),
    }
}

fn host() -> HostCounters {
    HostCounters {
        icmp_in_errors: Some(1),
        tcp_retrans: Some(1),
        udp_rcvbuf_errors: Some(1),
        icmp6_in_errors: Some(1),
        udp6_in_errors: Some(1),
        udp6_rcvbuf_errors: Some(1),
        ip6_in_discards: Some(1),
        ip6_out_discards: Some(1),
        ip6_out_no_routes: Some(1),
        softnet_dropped: Some(1),
        oom_kills: Some(1),
        swap_in: Some(1),
        swap_out: Some(1),
        cpu_stall_us: Some(1),
        io_stall_us: Some(1),
        memory_stall_us: Some(1),
        softnet_time_squeeze: Some(1),
        cpu_full_stall_us: Some(1),
        io_full_stall_us: Some(1),
        memory_full_stall_us: Some(1),
        rfkill: Some(vec![RfkillRadio { kind: text(), soft: Some(true), hard: Some(true) }]),
        power_supplies: Some(vec![PowerSupply { kind: text(), online: Some(true), status: Some(text()) }]),
        cpu_khz: Some(1),
        cpu_max_khz: Some(1),
        core_throttles: Some(1),
        package_throttles: Some(1),
        tunnel_up: Some(true),
        vpn_active: Some(true),
        pcie_errors: Some(vec![PcieErrors { iface: text(), correctable: Some(1), nonfatal: Some(1), fatal: Some(1) }]),
        trace_dropped: Some(1),
    }
}

fn packets() -> PacketCounters {
    PacketCounters {
        ip: ones![
            IpCounters: ip_in_discards ip_out_discards ip_out_no_routes ip_in_hdr_errors ip_in_no_routes
            ip_in_csum_errors ip_in_ce_pkts ip_in_mcast_pkts ip_in_bcast_pkts
        ],
        icmp: ones![
            IcmpCounters: icmp_in_dest_unreachs icmp_in_time_excds icmp_in_param_probs icmp_in_src_quenchs
            icmp_in_redirects icmp_out_dest_unreachs icmp_out_time_excds icmp_out_param_probs icmp_out_src_quenchs
            icmp_out_redirects
        ],
        udp: ones![
            UdpCounters: udp_in_errors udp_no_ports udp_sndbuf_errors udp_in_csum_errors
        ],
        tcp: ones![
            TcpCounters: tcp_out_segs tcp_in_segs tcp_attempt_fails tcp_estab_resets tcp_out_rsts tcp_curr_estab
        ],
        tcp_ext: ones![
            TcpExtCounters: tcp_timeouts tcp_syn_retrans tcp_lost_retransmit tcp_listen_drops tcp_backlog_drop
            tcp_rcvq_drop tcp_abort_on_timeout tcp_abort_on_memory tcp_out_of_order
        ],
    }
}

fn cpu() -> CpuCounters {
    CpuCounters {
        cpu_busiest_pct: Some(1.0),
        cpu_irq_pct: Some(1.0),
        cpu_softirq_pct: Some(1.0),
        cpu_iowait_pct: Some(1.0),
        cpu_steal_pct: Some(1.0),
        procs_running: Some(1),
        procs_blocked: Some(1),
        net_softirqs: Some(1),
        net_softirqs_busiest_pct: Some(1.0),
        irq_stall_us: Some(1),
    }
}

fn sockets() -> SocketLevels {
    ones![
        SocketLevels: sockets_used tcp_inuse tcp_orphan tcp_tw tcp_alloc tcp_mem_pages udp_inuse udp_mem_pages
        tcp6_inuse udp6_inuse conntrack_count conntrack_max
    ]
}

fn tcp_settings() -> TcpSettings {
    TcpSettings {
        tcp_congestion: Some(CongestionControl::Cubic),
        tcp_ecn: Some(1),
        tcp_rmem: Some([1; 3]),
        tcp_wmem: Some([1; 3]),
        tcp_mem: Some([1; 3]),
    }
}

fn system() -> SystemLevels {
    SystemLevels {
        secs: Some(60.0),
        cpu_governor: Some(CpuGovernor::Schedutil),
        cpu_idle_exit_us: Some(1),
        swap_total_kb: Some(1),
        swap_used_kb: Some(1),
        disk_reads: Some(1),
        disk_read_ms: Some(1),
        disk_writes: Some(1),
        disk_write_ms: Some(1),
        fs_errors: Some(1),
    }
}
