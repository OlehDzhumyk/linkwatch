//! The packet counters (task 0683).

use super::tests::Tree;
use super::*;
use serde_json::{Value, json};
use std::io::ErrorKind;

const S: u64 = 1_000_000_000;

/// Field, protocol and name of each counter that is a change.
const COUNTERS: [[&str; 3]; 35] = [
    ["ip_in_hdr_errors", "Ip", "InHdrErrors"],
    ["ip_in_discards", "Ip", "InDiscards"],
    ["ip_out_discards", "Ip", "OutDiscards"],
    ["ip_out_no_routes", "Ip", "OutNoRoutes"],
    ["ip_in_no_routes", "IpExt", "InNoRoutes"],
    ["ip_in_csum_errors", "IpExt", "InCsumErrors"],
    ["ip_in_ce_pkts", "IpExt", "InCEPkts"],
    ["ip_in_mcast_pkts", "IpExt", "InMcastPkts"],
    ["ip_in_bcast_pkts", "IpExt", "InBcastPkts"],
    ["icmp_in_dest_unreachs", "Icmp", "InDestUnreachs"],
    ["icmp_in_time_excds", "Icmp", "InTimeExcds"],
    ["icmp_in_src_quenchs", "Icmp", "InSrcQuenchs"],
    ["icmp_in_redirects", "Icmp", "InRedirects"],
    ["icmp_out_dest_unreachs", "Icmp", "OutDestUnreachs"],
    ["icmp_out_time_excds", "Icmp", "OutTimeExcds"],
    ["icmp_out_src_quenchs", "Icmp", "OutSrcQuenchs"],
    ["icmp_out_redirects", "Icmp", "OutRedirects"],
    ["udp_in_errors", "Udp", "InErrors"],
    ["udp_no_ports", "Udp", "NoPorts"],
    ["udp_sndbuf_errors", "Udp", "SndbufErrors"],
    ["udp_in_csum_errors", "Udp", "InCsumErrors"],
    ["tcp_out_segs", "Tcp", "OutSegs"],
    ["tcp_in_segs", "Tcp", "InSegs"],
    ["tcp_attempt_fails", "Tcp", "AttemptFails"],
    ["tcp_estab_resets", "Tcp", "EstabResets"],
    ["tcp_out_rsts", "Tcp", "OutRsts"],
    ["tcp_timeouts", "TcpExt", "TCPTimeouts"],
    ["tcp_syn_retrans", "TcpExt", "TCPSynRetrans"],
    ["tcp_lost_retransmit", "TcpExt", "TCPLostRetransmit"],
    ["tcp_listen_drops", "TcpExt", "ListenDrops"],
    ["tcp_backlog_drop", "TcpExt", "TCPBacklogDrop"],
    ["tcp_rcvq_drop", "TcpExt", "TCPRcvQDrop"],
    ["tcp_abort_on_timeout", "TcpExt", "TCPAbortOnTimeout"],
    ["tcp_abort_on_memory", "TcpExt", "TCPAbortOnMemory"],
    ["tcp_out_of_order", "TcpExt", "TCPOFOQueue"],
];

fn stored(c: &RunCounters) -> Value {
    serde_json::to_value(c).unwrap()["packets"].clone()
}

#[test]
fn each_counter_has_its_own_place_and_starts_with_0_and_an_unchanged_one_is_left_out() {
    let t = Tree::new();
    let mut c = t.collector();
    let place = |protocol: &str, name: &str| COUNTERS.iter().position(|[_, p, n]| (*p, *n) == (protocol, name));
    // `CurrEstab` is the only name that is no change.
    let round = |grown: i64| t.proc_net(4, |p, n| place(p, n).map_or(12, |at| 700_000 + grown * (1 + at as i64)));
    round(0);
    let first = c.read(S);
    assert_eq!((first.secs, &first.not_seen), (None, &vec![]));
    let mut want: Value = COUNTERS.iter().map(|[field, ..]| (field.to_string(), json!(0))).collect();
    want["tcp_curr_estab"] = json!(12);
    assert_eq!(stored(&first), want, "0 says that it was read; no raw total");
    round(1);
    let mut want: Value = COUNTERS.iter().zip(1..).map(|([field, ..], n)| (field.to_string(), json!(n))).collect();
    want["tcp_curr_estab"] = json!(12);
    let second = c.read(11 * S);
    assert_eq!((stored(&second), &second.not_seen), (want, &vec![]));
    let third = c.read(21 * S);
    assert_eq!((stored(&third), &third.not_seen), (json!({"tcp_curr_estab": 12}), &vec![]), "nothing changed; the level stays");
}

/// H2, H3: what is not known is in `not_seen`, so a field that is absent for another reason did not change.
#[test]
fn a_change_that_is_not_known_is_named_and_is_never_unchanged() {
    let t = Tree::new();
    let mut c = t.collector();
    let mut read = |segments: i64, secs: u64| {
        t.proc_net(4, |_, name| if name == "OutSegs" { segments } else { 55 });
        let r = c.read(secs * S);
        (stored(&r)["tcp_out_segs"].as_u64(), r.not_seen)
    };
    let named = || vec!["tcp_out_segs".to_string()];
    assert_eq!(read(500, 1), (Some(0), vec![]));
    assert_eq!(read(530, 2), (Some(30), vec![]));
    assert_eq!(read(20, 3), (None, named()), "lower than before");
    assert_eq!(read(25, 4), (Some(5), vec![]), "from the lower value on");
    assert_eq!(read(-1, 5), (None, named()), "no count");
    assert_eq!(read(90, 6), (None, named()), "no value at the read before");
    assert_eq!(read(90, 7), (None, vec![]), "unchanged");
}

#[test]
fn a_missing_file_or_a_broken_pair_of_lines_names_each_counter_of_it() {
    let t = Tree::new();
    let mut c = t.collector();
    c.read(S);
    assert_eq!(c.sources(), [(ReaderName::ProcSnmp, Ok(())), (ReaderName::ProcNetstat, Ok(()))]);
    let names = |protocols: &[&str]| -> Vec<&str> {
        let mut n: Vec<&str> = COUNTERS.iter().filter(|[_, p, _]| protocols.contains(p)).map(|[field, ..]| *field).collect();
        n.sort_unstable();
        n
    };
    let sorted = |mut r: RunCounters| {
        r.not_seen.sort_unstable();
        r.not_seen
    };
    t.remove("proc/net/netstat");
    assert_eq!(sorted(c.read(2 * S)), names(&["IpExt", "TcpExt"]));
    assert_eq!(c.sources(), [(ReaderName::ProcSnmp, Ok(())), (ReaderName::ProcNetstat, Err(ErrorKind::NotFound))]);
    // A value too few: nobody knows which name lost it. The other protocols are read.
    t.proc_net(4, |_, _| 55);
    c.read(3 * S);
    let file = std::fs::read_to_string(t.0.join("proc/net/netstat")).unwrap();
    let cut = file.trim_end().rsplit_once(' ').unwrap().0;
    t.put("proc/net/netstat", cut);
    assert_eq!(sorted(c.read(4 * S)), names(&["IpExt"]));
    t.put("proc/net/netstat", "no counters here\n");
    c.read(5 * S);
    assert_eq!(c.sources()[1], (ReaderName::ProcNetstat, Err(ErrorKind::InvalidData)));
}

/// I2: the host counters and the packet counters use one read of the file.
#[test]
fn snmp_is_read_one_time_in_each_round() {
    let t = Tree::new();
    let mut c = t.collector();
    sys::READS.with_borrow_mut(Vec::clear);
    for round in 1..=3 {
        c.read(round * 60 * S);
        for name in ["snmp", "netstat"] {
            let file = t.0.join("proc/net").join(name);
            assert_eq!(sys::READS.with_borrow(|r| r.iter().filter(|p| **p == file).count() as u64), round, "{name}");
        }
    }
}

#[test]
fn the_packets_of_a_path_are_changes_and_another_adapter_gives_none() {
    let t = Tree::new();
    let mut c = t.collector();
    let mut read = |secs: u64| {
        let r = c.read(secs * S);
        let packets = r.links[0].packets.as_ref().map(|p| (p.tx_packets, p.rx_multicast));
        (packets, r.not_seen)
    };
    let both = || ["eth0:tx_packets", "eth0:rx_multicast"].map(String::from).to_vec();
    assert_eq!(read(1), (Some((Some(0), Some(0))), vec![]));
    t.packets(730, 70);
    assert_eq!(read(2), (Some((Some(30), None)), vec![]), "no new multicast packet");
    t.link(9, 5);
    t.packets(5000, 900);
    assert_eq!(read(3), (Some((None, None)), both()), "a new interface index with higher totals");
    t.packets(5001, 902);
    assert_eq!(read(4), (Some((Some(1), Some(2))), vec![]));
    t.remove("sys/class/net/eth0/statistics/multicast");
    assert_eq!(read(5), (Some((None, None)), vec!["eth0:rx_multicast".to_string()]));
    t.remove("sys/class/net/eth0");
    assert_eq!(read(6), (None, vec!["eth0".to_string()]));
    t.link(9, 5);
    assert_eq!(read(7), (Some((None, None)), both()), "no read before to compare with");
}
