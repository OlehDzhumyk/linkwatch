//! The guest copy of a counters line.

use super::*;

/// Task 0677: the new counters are changes without a name or an address, so a guest gets them, 0 also.
#[test]
fn a_guest_keeps_the_small_values_of_the_host() {
    let host = serde_json::json!({"softnet_time_squeeze": 4, "cpu_full_stall_us": 0, "io_full_stall_us": 12, "memory_full_stall_us": 13,
        "icmp6_in_errors": 0, "udp6_in_errors": 22, "udp6_rcvbuf_errors": 23, "ip6_in_discards": 24, "ip6_out_discards": 25,
        "ip6_out_no_routes": 26});
    let sources: Vec<&String> = host.as_object().unwrap().keys().collect();
    let line = serde_json::json!({"host": host, "not_seen": sources});
    let e = Envelope { rec: Record::Counters(serde_json::from_value(line.clone()).unwrap()), ..env(EventKind::Unknown) };
    let got: serde_json::Value = serde_json::from_str(&json(&for_role(&e, &guest()))).unwrap();
    assert_eq!((&got["host"], &got["not_seen"]), (&line["host"], &line["not_seen"]));
}

/// Task 0683: changes, levels and codes of the whole host, without a name, an address or a raw total: a guest gets each
/// one, 0 also.
#[test]
fn a_guest_keeps_the_packets_the_sockets_and_the_settings() {
    let mut line: serde_json::Value = serde_json::from_str(
        r#"{
        "type": "counters", "secs": 10.0, "host": {},
        "links": [{"iface": "eth0", "packets": {"tx_packets": 0, "rx_multicast": 2}, "igmp": {"groups": 3, "querier": "v2"}}],
        "packets": {
            "ip_in_discards": 0, "ip_out_discards": 11, "ip_out_no_routes": 12, "ip_in_hdr_errors": 13, "ip_in_no_routes": 14,
            "ip_in_csum_errors": 15, "ip_in_ce_pkts": 16, "ip_in_mcast_pkts": 17, "ip_in_bcast_pkts": 18,
            "icmp_in_dest_unreachs": 19, "icmp_in_time_excds": 20, "icmp_in_param_probs": 21, "icmp_in_src_quenchs": 22,
            "icmp_in_redirects": 23, "icmp_out_dest_unreachs": 24, "icmp_out_time_excds": 25, "icmp_out_param_probs": 26,
            "icmp_out_src_quenchs": 27, "icmp_out_redirects": 28, "udp_in_errors": 29, "udp_no_ports": 30, "udp_sndbuf_errors": 31,
            "udp_in_csum_errors": 32, "tcp_out_segs": 33, "tcp_in_segs": 34, "tcp_attempt_fails": 35, "tcp_estab_resets": 36,
            "tcp_out_rsts": 37, "tcp_curr_estab": 38, "tcp_timeouts": 39, "tcp_syn_retrans": 40, "tcp_lost_retransmit": 41,
            "tcp_listen_drops": 42, "tcp_backlog_drop": 43, "tcp_rcvq_drop": 44, "tcp_abort_on_timeout": 45,
            "tcp_abort_on_memory": 46, "tcp_out_of_order": 47
        },
        "sockets": {
            "sockets_used": 0, "tcp_inuse": 61, "tcp_orphan": 62, "tcp_tw": 63, "tcp_alloc": 64, "tcp_mem_pages": 65,
            "udp_inuse": 66, "udp_mem_pages": 67, "tcp6_inuse": 68, "udp6_inuse": 69, "conntrack_count": 70, "conntrack_max": 71
        },
        "tcp_settings": {"tcp_congestion": "cubic", "tcp_ecn": 2, "tcp_rmem": [1, 2, 3], "tcp_wmem": [4, 5, 6], "tcp_mem": [7, 8, 9]}
    }"#,
    )
    .unwrap();
    // Each name of a new field is a source of `not_seen` too.
    let group = |v: &serde_json::Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect() };
    let link = ["eth0:tx_packets", "eth0:rx_multicast", "eth0:igmp"].map(String::from).to_vec();
    line["not_seen"] = serde_json::json!([group(&line["packets"]), group(&line["sockets"]), group(&line["tcp_settings"]), link].concat());
    let e = Envelope { rec: serde_json::from_value(line.clone()).unwrap(), ..env(EventKind::Unknown) };
    assert_eq!(serde_json::to_value(&e.rec).unwrap(), line, "the test names each field that the record has");
    assert_eq!(serde_json::to_value(&for_role(&e, &guest()).rec).unwrap(), line);
}

/// Task 0684: a guest gets each share, change and level of the host, 0 also.
#[test]
fn a_guest_keeps_what_the_host_did() {
    let mut line: serde_json::Value = serde_json::from_str(
        r#"{
        "type": "counters", "secs": 10.0, "host": {},
        "links": [{"iface": "eth0", "interrupts": {"count": 0, "busiest_cpu": 11, "busiest_pct": 12.5}}],
        "cpu": {
            "cpu_busiest_pct": 0.0, "cpu_irq_pct": 1.5, "cpu_softirq_pct": 2.5, "cpu_iowait_pct": 3.5, "cpu_steal_pct": 4.5,
            "procs_running": 0, "procs_blocked": 6, "net_softirqs": 7, "net_softirqs_busiest_pct": 8.5, "irq_stall_us": 9
        },
        "own": {"own_cpu_ms": 0, "own_cpu_wait_us": 21, "own_forced_switches": 22, "own_rss_kb": 23},
        "system": {
            "secs": 60.0, "cpu_governor": "schedutil", "cpu_idle_exit_us": 31, "swap_total_kb": 32, "swap_used_kb": 0,
            "disk_reads": 33, "disk_read_ms": 34, "disk_writes": 35, "disk_write_ms": 36, "fs_errors": 37
        },
        "virtual_machine": false
    }"#,
    )
    .unwrap();
    // Each value but two is a source of `not_seen` too.
    let groups = ["cpu", "own", "system"];
    let mut names: Vec<String> = groups.iter().flat_map(|g| line[*g].as_object().unwrap().keys().cloned()).collect();
    names.retain(|n| n != "net_softirqs_busiest_pct" && n != "secs");
    names.extend(["eth0:interrupts", "virtual_machine"].map(String::from));
    line["not_seen"] = serde_json::json!(names);
    let e = Envelope { rec: serde_json::from_value(line.clone()).unwrap(), ..env(EventKind::Unknown) };
    assert_eq!(serde_json::to_value(&e.rec).unwrap(), line, "the test names each field that the record has");
    // A raw total is for the owner.
    line["system"].as_object_mut().unwrap().remove("fs_errors");
    assert_eq!(serde_json::to_value(&for_role(&e, &guest()).rec).unwrap(), line);
}

/// Task 0650: a guest sees the change of the transmit watchdog and its limits, never the raw total.
#[test]
fn a_guest_gets_the_watchdog_without_its_total() {
    use crate::model::{LinkCounters, RunCounters, TxWatchdog, WatchdogMeaning, WatchdogWhy};
    let line = |total| {
        let w = TxWatchdog { queues: 4, total, grew: Some(2), why: Some(WatchdogWhy::QueuesChanged), meaning: WatchdogMeaning::Counts };
        let link = LinkCounters { iface: "eth0".into(), tx_errors: Some(3), tx_watchdog: Some(w), ..Default::default() };
        Envelope { rec: Record::Counters(RunCounters { links: vec![link], ..Default::default() }), ..env(EventKind::Unknown) }
    };
    assert_eq!(*for_role(&line(Some(977)), &Reader::Owner), line(Some(977)), "the owner gets the line as stored");
    assert_eq!(*for_role(&line(Some(977)), &guest()), line(None));
}
