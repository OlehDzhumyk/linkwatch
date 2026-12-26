//! The packet counters, the levels of 60 s and the settings (task 0683).

use super::system_tests::SYSTEM_READERS;
use super::tests::Tree;
use super::*;
use crate::model::{CongestionControl, IgmpLevel, IgmpQuerier, SocketLevels, TcpSettings};
use serde_json::{Value, json};
use std::io::ErrorKind;

const S: u64 = 1_000_000_000;

/// Field, protocol and name of each counter that is a change.
const COUNTERS: [[&str; 3]; 37] = [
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
    ["icmp_in_param_probs", "Icmp", "InParmProbs"],
    ["icmp_in_src_quenchs", "Icmp", "InSrcQuenchs"],
    ["icmp_in_redirects", "Icmp", "InRedirects"],
    ["icmp_out_dest_unreachs", "Icmp", "OutDestUnreachs"],
    ["icmp_out_time_excds", "Icmp", "OutTimeExcds"],
    ["icmp_out_param_probs", "Icmp", "OutParmProbs"],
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
    assert_eq!(c.sources()[..2], [(ReaderName::ProcSnmp, Ok(())), (ReaderName::ProcNetstat, Ok(()))]);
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
    assert_eq!(c.sources()[..2], [(ReaderName::ProcSnmp, Ok(())), (ReaderName::ProcNetstat, Err(ErrorKind::NotFound))]);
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
    let (mut c, mut levels) = (t.collector(), new_levels(&t));
    sys::READS.with_borrow_mut(Vec::clear);
    for round in 1..=3 {
        let mut line = c.read(round * 60 * S);
        levels.add(round * 60 * S, &mut line);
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
        (packets, r.not_seen.into_iter().filter(|n| n != "eth0:interrupts").collect::<Vec<_>>())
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

/// Two interfaces with groups; `docker0` is not monitored. The addresses are those of the kernel's own text form.
const IGMP: &str = "Idx\tDevice    : Count Querier\tGroup    Users Timer\tReporter\n\
    1\tlo        :     1      V3\n\t\t\t\t010000E0     1 0:00000000\t\t0\n\
    2\teth0      :     3      V2\n\t\t\t\tFB0000E0     1 0:00000000\t\t0\n\t\t\t\tFAFFFFEF     1 0:00000000\t\t0\n\
    \t\t\t\t010000E0     1 0:00000000\t\t0\n\
    7\tdocker0   :     1      V3\n\t\t\t\t010000E0     1 0:00000000\t\t0\n";

fn levels_tree() -> Tree {
    let t = Tree::new();
    t.put(
        "proc/net/sockstat",
        "sockets: used 331\nTCP: inuse 14 orphan 0 tw 3 alloc 20 mem 2\nUDP: inuse 8 mem 4\nUDPLITE: inuse 0\nRAW: inuse 1\nFRAG: inuse 0 memory 0\n",
    );
    t.put("proc/net/sockstat6", "TCP6: inuse 5\nUDP6: inuse 6\nUDPLITE6: inuse 0\nRAW6: inuse 1\nFRAG6: inuse 0 memory 0\n");
    t.put("proc/sys/net/netfilter/nf_conntrack_count", "41\n");
    t.put("proc/sys/net/netfilter/nf_conntrack_max", "65536\n");
    t.put("proc/net/igmp", IGMP);
    t.system();
    let settings = [
        ("tcp_congestion_control", "cubic\n"),
        ("tcp_ecn", "2\n"),
        ("tcp_rmem", "4096\t131072\t6291456\n"),
        ("tcp_wmem", "4096\t16384\t4194304\n"),
        ("tcp_mem", "91875\t122502\t183750\n"),
    ];
    settings.iter().for_each(|(name, text)| t.put(&format!("proc/sys/net/ipv4/{name}"), text));
    t
}

fn new_levels(t: &Tree) -> HostLevels {
    HostLevels::new(&t.0, &t.0)
}

/// One round of the levels alone, on a line with the paths `ifaces`.
fn round(levels: &mut HostLevels, secs: u64, ifaces: &[&str]) -> (RunCounters, Vec<SourceRead>) {
    let links = ifaces.iter().map(|i| LinkCounters { iface: i.to_string(), ..Default::default() }).collect();
    let mut line = RunCounters { links, ..Default::default() };
    let mut sources = levels.add(secs * S, &mut line);
    sources.retain(|(r, _)| !SYSTEM_READERS.contains(r));
    (line, sources)
}

#[test]
fn the_levels_come_each_60_s_and_the_settings_one_time() {
    let t = levels_tree();
    let mut levels = new_levels(&t);
    let (first, sources) = round(&mut levels, 5, &["eth0"]);
    let want = SocketLevels {
        sockets_used: Some(331),
        tcp_inuse: Some(14),
        tcp_orphan: Some(0),
        tcp_tw: Some(3),
        tcp_alloc: Some(20),
        tcp_mem_pages: Some(2),
        udp_inuse: Some(8),
        udp_mem_pages: Some(4),
        tcp6_inuse: Some(5),
        udp6_inuse: Some(6),
        conntrack_count: Some(41),
        conntrack_max: Some(65536),
    };
    assert_eq!((first.sockets.as_deref(), &first.not_seen), (Some(&want), &vec![]));
    let settings = TcpSettings {
        tcp_congestion: Some(CongestionControl::Cubic),
        tcp_ecn: Some(2),
        tcp_rmem: Some([4096, 131_072, 6_291_456]),
        tcp_wmem: Some([4096, 16384, 4_194_304]),
        tcp_mem: Some([91875, 122_502, 183_750]),
    };
    assert_eq!(first.tcp_settings.as_deref(), Some(&settings));
    let periodic = [ReaderName::Sockets, ReaderName::Conntrack, ReaderName::IgmpGroups].map(|r| (r, Ok(())));
    assert_eq!(sources, [&periodic[..], &[(ReaderName::TcpSettings, Ok(()))]].concat());
    for secs in [15, 25, 64] {
        let bare = RunCounters { links: vec![LinkCounters { iface: "eth0".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(round(&mut levels, secs, &["eth0"]), (bare, vec![]), "not due: no group and no name in not_seen");
    }
    let (next, sources) = round(&mut levels, 65, &["eth0"]);
    assert_eq!((next.sockets.as_deref(), &next.tcp_settings), (Some(&want), &None), "a level that did not change is there again");
    assert_eq!(sources, periodic);
}

/// Rejects: no module nf_conntrack is "missing", never 0 connections. IPv6 off is no 0 too.
#[test]
fn a_level_without_its_source_is_missing_and_not_0() {
    let t = levels_tree();
    t.remove("proc/sys/net/netfilter");
    t.remove("proc/net/sockstat6");
    let mut levels = new_levels(&t);
    let (line, sources) = round(&mut levels, 1, &["eth0"]);
    let sockets = serde_json::to_value(line.sockets).unwrap();
    for name in ["tcp6_inuse", "udp6_inuse", "conntrack_count", "conntrack_max"] {
        assert_eq!(sockets.get(name), None, "{sockets}");
    }
    assert_eq!(line.not_seen, ["tcp6_inuse", "udp6_inuse", "conntrack_count", "conntrack_max"]);
    assert_eq!(sources[..2], [(ReaderName::Sockets, Ok(())), (ReaderName::Conntrack, Err(ErrorKind::NotFound))]);
    // Nothing at all: the group says that the round was due.
    let (line, _) = round(&mut HostLevels::new(t.0.join("none"), t.0.join("none")), 1, &[]);
    assert_eq!((line.sockets, line.not_seen.len()), (Some(Box::default()), 12 + 9 + 5 + 1));
}

/// I3, H5: the groups are counted, and no address, reporter or other interface is in the line.
#[test]
fn the_multicast_groups_of_a_path_are_a_count_without_an_address() {
    let t = levels_tree();
    let mut levels = new_levels(&t);
    let (line, _) = round(&mut levels, 1, &["eth0", "eth", "Device"]);
    let groups: Vec<_> = line.links.iter().map(|l| l.igmp.clone()).collect();
    assert_eq!(groups, [Some(IgmpLevel { groups: 3, querier: IgmpQuerier::V2 }), None, None]);
    assert_eq!(line.not_seen, ["eth:igmp", "Device:igmp"], "a path without IPv4 is not in the file");
    let text = serde_json::to_string(&line).unwrap();
    for hidden in ["E0", "FAFFFFEF", "docker0"] {
        assert!(!text.contains(hidden), "{hidden} in {text}");
    }
    // The other counters of the line did not see the path: no second name for it.
    let mut gone = RunCounters { links: line.links[..1].to_vec(), not_seen: vec!["eth0".into()], ..Default::default() };
    gone.links[0].igmp = None;
    levels.add(100 * S, &mut gone);
    assert_eq!((&gone.links[0].igmp, &gone.not_seen), (&None, &vec!["eth0".to_string()]));
}

#[test]
fn settings_that_are_not_read_get_three_tries_and_one_value_ends_them() {
    let t = levels_tree();
    let settings = "proc/sys/net/ipv4";
    t.remove(settings);
    let mut levels = new_levels(&t);
    let mut read = |secs: u64| {
        let (line, sources) = round(&mut levels, secs, &[]);
        (line.tcp_settings, line.not_seen, sources.into_iter().find(|(r, _)| *r == ReaderName::TcpSettings).map(|(_, r)| r))
    };
    let names = ["tcp_congestion", "tcp_ecn", "tcp_rmem", "tcp_wmem", "tcp_mem"].map(String::from).to_vec();
    for secs in [0, 60, 120] {
        assert_eq!(read(secs), (None, names.clone(), Some(Err(ErrorKind::NotFound))), "{secs}");
    }
    t.put(&format!("{settings}/tcp_ecn"), "1\n");
    assert_eq!(read(180), (None, vec![], None), "no fourth try");
    // A control of another name is a class, not a text; two numbers are no buffer limits.
    t.put(&format!("{settings}/tcp_congestion_control"), "my_module\n");
    t.put(&format!("{settings}/tcp_rmem"), "4096 131072\n");
    let (line, sources) = round(&mut new_levels(&t), 1, &[]);
    let want = TcpSettings { tcp_congestion: Some(CongestionControl::Other), tcp_ecn: Some(1), ..Default::default() };
    assert_eq!((line.tcp_settings.as_deref(), &line.not_seen[..]), (Some(&want), &names[2..]));
    assert_eq!(sources.last(), Some(&(ReaderName::TcpSettings, Ok(()))));
}

/// Task 0848: a system without these files names none of these sources, and no group of a line looks
/// like "unchanged". The same tree on Linux names each of them.
#[test]
fn a_system_without_the_files_has_no_group_and_no_name() {
    let t = Tree::new();
    let root = t.0.join("none");
    for (built, names) in [(false, [21, 21, 21]), (true, [21 + 51 + 27, 21 + 51, 21 + 51 + 27])] {
        let mut c = Collector { built, ..Collector::new(&root, vec!["eth0".into()]) };
        let mut levels = HostLevels::new(&root, &root);
        levels.built = built;
        for (secs, names) in [1, 11, 61].into_iter().zip(names) {
            let mut line = c.read(secs * S);
            levels.add(secs * S, &mut line);
            assert_eq!(line.not_seen.len(), names, "{built} {secs}: {:?}", line.not_seen);
            assert_eq!(
                (line.packets.is_some(), line.cpu.is_some(), line.own.is_some(), line.sockets.is_some()),
                (built, built, built, built && secs != 11),
                "{secs}"
            );
            assert_eq!((line.tcp_settings, &line.links[0].igmp), (None, &None), "{built} {secs}");
        }
    }
}

/// Task 0848, I3: a file that is there and cannot be read keeps its own cause; "no such source" would be false. A
/// directory in place of the file fails for root too.
#[test]
fn the_cause_of_a_failed_read_is_kept() {
    let t = levels_tree();
    let files = ["net/snmp", "net/netstat", "net/sockstat", "sys/net/netfilter/nf_conntrack_count", "net/igmp"];
    t.remove("proc/sys/net/ipv4");
    for file in files.into_iter().chain(["sys/net/ipv4/tcp_congestion_control"]) {
        let path = t.0.join("proc").join(file);
        let _ = std::fs::remove_file(&path);
        std::fs::create_dir_all(path).unwrap();
    }
    t.remove("proc/net/sockstat6");
    let mut c = t.collector();
    let mut line = c.read(S);
    let mut sources = [c.sources()[..2].to_vec(), new_levels(&t).add(S, &mut line)].concat();
    sources.retain(|(r, _)| !SYSTEM_READERS.contains(r));
    use ReaderName::*;
    let readers = [ProcSnmp, ProcNetstat, Sockets, Conntrack, IgmpGroups, TcpSettings];
    assert_eq!(sources, readers.map(|r| (r, Err(ErrorKind::IsADirectory))));
    let refused = Err::<String, _>(ErrorKind::PermissionDenied.into());
    assert_eq!(outcome(&refused, false), Err(ErrorKind::PermissionDenied));
}

/// Task 0848: each word of the kernel has its own class.
#[test]
fn each_querier_and_each_congestion_control_has_its_own_class() {
    use CongestionControl::*;
    let t = levels_tree();
    let read = || round(&mut new_levels(&t), 1, &["eth0"]).0;
    let queriers = [("V1", IgmpQuerier::V1), ("V2", IgmpQuerier::V2), ("V3", IgmpQuerier::V3), ("V4", IgmpQuerier::Other)];
    for (word, want) in queriers {
        t.put("proc/net/igmp", &IGMP.replace("V2", word));
        assert_eq!(read().links[0].igmp.as_ref().map(|i| i.querier), Some(want), "{word}");
    }
    let controls =
        [("cubic", Cubic), ("bbr", Bbr), ("reno", Reno), ("dctcp", Dctcp), ("westwood", Westwood), ("htcp", Htcp), ("vegas", Vegas)];
    for (word, want) in controls {
        t.put("proc/sys/net/ipv4/tcp_congestion_control", &format!("{word}\n"));
        assert_eq!(read().tcp_settings.and_then(|s| s.tcp_congestion), Some(want), "{word}");
    }
}
