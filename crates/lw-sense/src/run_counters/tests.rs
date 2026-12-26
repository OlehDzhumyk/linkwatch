use super::*;
use crate::model::{HostCounters, LinkCounters};
use std::path::Path;

const S: u64 = 1_000_000_000;

/// The counters of `/proc/net/snmp6` that are read, in the order of the file.
const SNMP6: [&str; 6] = ["Ip6InDiscards", "Ip6OutDiscards", "Ip6OutNoRoutes", "Icmp6InErrors", "Udp6InErrors", "Udp6RcvbufErrors"];

/// `/proc/net/snmp6` as the kernel writes it (`%-32s\t%lu`), with names that begin or end like others.
fn snmp6(values: &[(&str, u64)]) -> String {
    let others = [("Ip6InReceives", 991), ("Icmp6InErrorsX", 992), ("UdpLite6InErrors", 993), ("UdpLite6RcvbufErrors", 994)];
    others.iter().chain(values).map(|(name, v)| format!("{name:<32}\t{v}\n")).collect()
}

/// The other names of `/proc/net/snmp` that are read, by protocol.
const SNMP: [(&str, &str); 4] = [
    ("Ip", "InHdrErrors InDiscards OutDiscards OutNoRoutes"),
    (
        "Icmp",
        "InDestUnreachs InTimeExcds InParmProbs InSrcQuenchs InRedirects OutDestUnreachs OutTimeExcds OutParmProbs OutSrcQuenchs OutRedirects",
    ),
    ("Tcp", "AttemptFails EstabResets CurrEstab InSegs OutSegs OutRsts"),
    ("Udp", "NoPorts InErrors SndbufErrors InCsumErrors"),
];

/// The names of `/proc/net/netstat` that are read.
const NETSTAT: [(&str, &str); 2] = [
    (
        "TcpExt",
        "ListenDrops TCPLostRetransmit TCPTimeouts TCPAbortOnMemory TCPAbortOnTimeout TCPBacklogDrop TCPRcvQDrop TCPOFOQueue TCPSynRetrans",
    ),
    ("IpExt", "InNoRoutes InMcastPkts InBcastPkts InCsumErrors InCEPkts"),
];

/// The two lines of `protocol`, as the kernel writes them.
fn two_lines(protocol: &str, columns: &[(&str, i64)]) -> String {
    let names: String = columns.iter().map(|(name, _)| format!(" {name}")).collect();
    let values: String = columns.iter().map(|(_, v)| format!(" {v}")).collect();
    format!("{protocol}:{names}\n{protocol}:{values}\n")
}

/// A fake `/` with one interface `eth0` and every source of the host.
pub(super) struct Tree(pub(super) PathBuf);

impl Tree {
    pub(super) fn new() -> Self {
        let t = Tree(std::env::temp_dir().join(format!("lw-sense-run-counters-{}", uuid::Uuid::new_v4())));
        t.link(2, 5);
        t.host(100, &[(0, 7), (1, 0)]);
        t.idle_cpu(0);
        t.put("proc/self/stat", "7 (linkwatch) S 1 7 7 0 -1 0 0 0 0 0 5 5 0 0 20 0 1 0 9 9 9\n");
        t.put("proc/self/status", "VmRSS:\t 9000 kB\n");
        t.put("proc/self/task/7/schedstat", "5 5 5\n");
        t.put("proc/self/task/7/status", "nonvoluntary_ctxt_switches:\t5\n");
        t.put("proc/interrupts", "      CPU0\n 45:   7   IO-APIC   45-edge   eth0\n");
        t.put(
            "proc/softirqs",
            "                    CPU0       CPU1\n      NET_TX:          1          2\n      NET_RX:          3          4\n",
        );
        t.put("proc/pressure/irq", "full avg10=0.00 avg60=0.00 avg300=0.00 total=9\n");
        t
    }

    pub(super) fn put(&self, path: &str, text: &str) {
        let p = self.0.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    pub(super) fn remove(&self, path: &str) {
        let p = self.0.join(path);
        if p.is_dir() { std::fs::remove_dir_all(p).unwrap() } else { std::fs::remove_file(p).unwrap() }
    }

    /// `eth0` with the interface index `ifindex`; every counter has the value `n`.
    pub(super) fn link(&self, ifindex: u64, n: u64) {
        let base = "sys/class/net/eth0";
        self.put(&format!("{base}/ifindex"), &format!("{ifindex}\n"));
        self.put(&format!("{base}/carrier_changes"), &format!("{n}\n"));
        self.put(&format!("{base}/device/uevent"), "DRIVER=planted\n");
        self.put(&format!("{base}/speed"), "1000\n");
        self.put(&format!("{base}/duplex"), "full\n");
        for name in ["rx_errors", "tx_errors", "rx_dropped", "tx_dropped", "rx_crc_errors", "rx_frame_errors"] {
            self.put(&format!("{base}/statistics/{name}"), &format!("{n}\n"));
        }
        self.packets(700, 70);
    }

    /// The packets of `eth0`: sent, and multicast received.
    pub(super) fn packets(&self, sent: u64, multicast: u64) {
        self.put("sys/class/net/eth0/statistics/tx_packets", &format!("{sent}\n"));
        self.put("sys/class/net/eth0/statistics/multicast", &format!("{multicast}\n"));
    }

    /// `/proc/net/snmp` and `/proc/net/netstat`: each packet counter has the value that `value` gives for its protocol
    /// and name, and each host counter the value `n`.
    pub(super) fn proc_net(&self, n: i64, value: impl Fn(&str, &str) -> i64) {
        let group = |(protocol, names): &(&'static str, &'static str)| {
            let mut columns = match *protocol {
                "Icmp" => vec![("InMsgs", 9), ("InErrors", n)],
                "Tcp" => vec![("MaxConn", -1), ("RetransSegs", n)],
                "Udp" => vec![("InDatagrams", 9), ("RcvbufErrors", n)],
                _ => Vec::new(),
            };
            columns.extend(names.split(' ').map(|name| (name, value(protocol, name))));
            two_lines(protocol, &columns)
        };
        let lite = two_lines("UdpLite", &[("InDatagrams", 0), ("RcvbufErrors", 0)]);
        self.put("proc/net/snmp", &(SNMP.iter().map(group).collect::<String>() + &lite));
        self.put("proc/net/netstat", &NETSTAT.iter().map(group).collect::<String>());
    }

    /// Every host counter has the value `n`; `softnet` is `(cpu, dropped)`, and `time_squeeze` of each CPU is 17.
    fn host(&self, n: u64, softnet: &[(u32, u32)]) {
        self.proc_net(i64::try_from(n).unwrap(), |_, _| 55);
        self.put("proc/net/snmp6", &snmp6(&SNMP6.map(|name| (name, n))));
        self.softnet(&softnet.iter().map(|(cpu, dropped)| (*cpu, *dropped, 17)).collect::<Vec<_>>());
        self.put("proc/vmstat", &format!("nr_free_pages 4\npswpin {n}\npswpout {n}\noom_kill {n}\n"));
        for name in ["cpu", "io", "memory"] {
            self.put(
                &format!("proc/pressure/{name}"),
                &format!("some avg10=0.00 avg60=0.00 avg300=0.00 total={n}\nfull avg10=0.00 avg60=0.00 avg300=0.00 total={n}\n"),
            );
        }
    }

    /// `(cpu, dropped, time_squeeze)` for each CPU.
    fn softnet(&self, cpus: &[(u32, u32, u32)]) {
        let line = |(cpu, d, t): &(u32, u32, u32)| format!("00000010 {d:08x} {t:08x} 0 0 0 0 0 0 0 0 0 {cpu:08x} 0 0\n");
        self.put("proc/net/softnet_stat", &cpus.iter().map(line).collect::<String>());
    }

    /// A host with one CPU that was idle for `ticks`.
    pub(super) fn idle_cpu(&self, ticks: u64) {
        let row = |name: &str| format!("{name} 1 2 3 {ticks} 5 6 7 8 0 0\n");
        self.put("proc/stat", &format!("{}{}procs_running 1\nprocs_blocked 0\n", row("cpu "), row("cpu0")));
    }

    pub(super) fn collector(&self) -> Clocked<'_> {
        Clocked { tree: self, collector: Collector::new(&self.0, vec!["eth0".into()]) }
    }
}

/// A collector on a host whose CPU time goes on between two reads, as on a real one.
pub(super) struct Clocked<'a> {
    tree: &'a Tree,
    collector: Collector,
}

impl Clocked<'_> {
    pub(super) fn read(&mut self, mono_ns: u64) -> RunCounters {
        self.tree.idle_cpu(mono_ns / 10_000_000);
        self.collector.read(mono_ns)
    }

    pub(super) fn sources(&self) -> &[SourceRead] {
        self.collector.sources()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The first path without its packets and interrupts, which `transport_tests.rs` and `irq_tests.rs` check.
fn eth0(c: &RunCounters) -> LinkCounters {
    LinkCounters { packets: None, interrupts: None, ..c.links.first().cloned().unwrap_or_default() }
}

/// Every counter of the path has the change `d`.
fn link_change(d: Option<u64>) -> LinkCounters {
    LinkCounters {
        iface: "eth0".into(),
        carrier_changes: d,
        rx_errors: d,
        tx_errors: d,
        rx_dropped: d,
        tx_dropped: d,
        rx_crc_errors: d,
        speed_mbps: Some(1000),
        duplex: Some("full".into()),
        tx_watchdog: None,
        packets: None,
        igmp: None,
        interrupts: None,
    }
}

/// Every counter of the host has the change `d`, and softnet the change `softnet` (`time_squeeze`: none or 0).
fn host_change(d: Option<u64>, softnet: Option<u64>) -> HostCounters {
    HostCounters {
        icmp_in_errors: d,
        tcp_retrans: d,
        udp_rcvbuf_errors: d,
        icmp6_in_errors: d,
        udp6_in_errors: d,
        udp6_rcvbuf_errors: d,
        ip6_in_discards: d,
        ip6_out_discards: d,
        ip6_out_no_routes: d,
        softnet_dropped: softnet,
        softnet_time_squeeze: softnet.map(|_| 0),
        oom_kills: d,
        swap_in: d,
        swap_out: d,
        cpu_stall_us: d,
        io_stall_us: d,
        memory_stall_us: d,
        cpu_full_stall_us: d,
        io_full_stall_us: d,
        memory_full_stall_us: d,
        ..Default::default()
    }
}

#[test]
fn carrier_changes_5_to_7_is_2_in_the_stored_sample_and_a_missing_file_is_null() {
    let t = Tree::new();
    t.remove("sys/class/net/eth0/statistics/rx_crc_errors");
    let mut c = t.collector();
    let first = c.read(S);
    assert_eq!(first.secs, None, "the first read");
    assert_eq!(eth0(&first), LinkCounters { rx_crc_errors: None, ..link_change(None) }, "the first read has no change");
    assert_eq!(first.host, HostCounters::default(), "the first read has no change");
    t.put("sys/class/net/eth0/carrier_changes", "7\n");
    t.host(103, &[(0, 9), (1, 1)]);
    let second = c.read(11 * S);
    assert_eq!(second.secs, Some(10.0));
    assert_eq!(eth0(&second), LinkCounters { carrier_changes: Some(2), rx_crc_errors: None, ..link_change(Some(0)) });
    assert_eq!(second.host, host_change(Some(3), Some(3)));
    assert_eq!(second.not_seen, ["eth0:rx_crc_errors"]);
}

#[test]
fn a_counter_that_goes_down_or_a_new_interface_gives_no_change() {
    let t = Tree::new();
    let mut c = t.collector();
    c.read(S);
    t.link(2, 1);
    t.host(1, &[(0, 7), (1, 0)]);
    let down = c.read(2 * S);
    assert_eq!(eth0(&down), link_change(None), "a driver reload: the counters start again");
    assert_eq!(down.host, host_change(None, Some(0)));
    assert!(down.not_seen.is_empty(), "the sources are there: {:?}", down.not_seen);
    t.link(9, 50);
    assert_eq!(eth0(&c.read(3 * S)), link_change(None), "a new interface index, also with higher counters");
    t.link(9, 51);
    assert_eq!(eth0(&c.read(4 * S)), link_change(Some(1)), "the read after is a normal change");
}

#[test]
fn an_interface_that_is_gone_is_not_seen_and_starts_again() {
    let t = Tree::new();
    let mut c = t.collector();
    c.read(S);
    t.remove("sys/class/net/eth0");
    let gone = c.read(2 * S);
    assert_eq!(gone.links, [LinkCounters { iface: "eth0".into(), ..Default::default() }]);
    assert_eq!(gone.not_seen, ["eth0"]);
    t.link(2, 5);
    assert_eq!(eth0(&c.read(3 * S)), link_change(None), "no read before to compare with");
}

#[test]
fn a_softnet_counter_wraps_at_32_bits_and_a_changed_cpu_set_gives_no_change() {
    let t = Tree::new();
    t.host(100, &[(0, u32::MAX - 1), (1, 4)]);
    let mut c = t.collector();
    c.read(S);
    t.host(100, &[(0, 2), (1, 5)]);
    assert_eq!(c.read(2 * S).host.softnet_dropped, Some(5), "4 over the wrap of cpu 0 and 1 of cpu 1");
    t.host(100, &[(0, 2)]);
    assert_eq!(c.read(3 * S).host.softnet_dropped, None, "a CPU went offline");
}

/// Task 0677, F3: another field than the drops, with the same rules for a wrap and for another set of CPUs.
#[test]
fn time_squeeze_wraps_for_each_cpu_and_a_changed_cpu_set_gives_no_change() {
    let t = Tree::new();
    let mut c = t.collector();
    let mut read = |cpus: &[(u32, u32, u32)], secs: u64| {
        t.softnet(cpus);
        let r = c.read(secs * S);
        assert!(r.not_seen.is_empty(), "the file is there: {:?}", r.not_seen);
        (r.host.softnet_dropped, r.host.softnet_time_squeeze)
    };
    assert_eq!(read(&[(0, 7, u32::MAX), (1, 0, 4)], 1), (None, None), "the first read");
    assert_eq!(read(&[(0, 7, 2), (1, 0, 5)], 2), (Some(0), Some(4)), "3 over the wrap of cpu 0 and 1 of cpu 1");
    assert_eq!(read(&[(0, 7, 2)], 3), (None, None), "cpu 1 went off");
    assert_eq!(read(&[(0, 7, 2), (1, 0, 9)], 4), (None, None), "cpu 1 came back");
    assert_eq!(read(&[(0, 8, 2), (1, 0, 9)], 5), (Some(1), Some(0)), "0 is the answer of the kernel");
}

/// Task 0677, F5: `full` is another value than `some`, and a kernel without the line gives no value, never 0.
#[test]
fn psi_full_is_absent_without_its_line_and_0_only_when_the_kernel_says_0() {
    let t = Tree::new();
    let mut c = t.collector();
    let mut read = |some: u64, full: &str, secs: u64| {
        t.put("proc/pressure/cpu", &format!("some avg10=0.00 avg60=0.00 avg300=0.00 total={some}\n{full}"));
        let r = c.read(secs * S);
        (r.host.cpu_stall_us, r.host.cpu_full_stall_us, r.not_seen)
    };
    let full = |total: u64| format!("full avg10=0.00 avg60=0.00 avg300=0.00 total={total}\n");
    let none = Vec::<String>::new;
    let missing = || vec!["cpu_full_stall_us".to_string()];
    assert_eq!(read(10, "", 1), (None, None, missing()), "before Linux 5.13");
    assert_eq!(read(15, "", 2), (Some(5), None, missing()));
    assert_eq!(read(15, &full(0), 3), (Some(0), None, none()), "no read before to compare with");
    assert_eq!(read(18, &full(0), 4), (Some(3), Some(0), none()), "the kernel says 0");
    assert_eq!(read(20, &full(7), 5), (Some(2), Some(7), none()));
    assert_eq!(read(21, &full(3), 6), (Some(1), None, none()), "a lower value");
    assert_eq!(read(21, "full avg10=x total=x\n", 7), (Some(0), None, missing()), "not a number");
}

/// Task 0677 round 2 (f2): each PSI field has its own file and its own line.
#[test]
fn each_psi_field_reads_its_own_file_and_line() {
    let t = Tree::new();
    let mut c = t.collector();
    let mut read = |growth: [u64; 6], secs: u64| {
        for (name, g) in ["cpu", "io", "memory"].into_iter().zip(growth.chunks(2)) {
            let line = |kind: &str, g: u64| format!("{kind} avg10=0.00 avg60=0.00 avg300=0.00 total={}\n", 100 + g);
            t.put(&format!("proc/pressure/{name}"), &(line("some", g[0]) + &line("full", g[1])));
        }
        let h = c.read(secs * S).host;
        [h.cpu_stall_us, h.cpu_full_stall_us, h.io_stall_us, h.io_full_stall_us, h.memory_stall_us, h.memory_full_stall_us]
    };
    read([0; 6], 1);
    assert_eq!(read([1, 2, 3, 4, 5, 6], 2), [1, 2, 3, 4, 5, 6].map(Some));
}

/// Task 0677, F4: each field has its own counter; one that this kernel does not have, or no file at all, is
/// "not read" and never 0.
#[test]
fn the_ipv6_errors_are_read_by_name_and_a_missing_counter_or_file_is_not_seen() {
    const FIELDS: [&str; 6] =
        ["icmp6_in_errors", "udp6_in_errors", "udp6_rcvbuf_errors", "ip6_in_discards", "ip6_out_discards", "ip6_out_no_routes"];
    let t = Tree::new();
    let mut c = t.collector();
    let mut read = |file: Option<String>, secs: u64| {
        match file {
            Some(text) => t.put("proc/net/snmp6", &text),
            None => t.remove("proc/net/snmp6"),
        }
        let RunCounters { host: h, not_seen, .. } = c.read(secs * S);
        let got = [h.icmp6_in_errors, h.udp6_in_errors, h.udp6_rcvbuf_errors, h.ip6_in_discards, h.ip6_out_discards, h.ip6_out_no_routes];
        (got, not_seen)
    };
    let all = |n: u64| SNMP6.map(|name| (name, n));
    read(Some(snmp6(&all(100))), 1);
    // In the order of the file: 1 to 6 more than before.
    let grown: Vec<_> = SNMP6.into_iter().zip(101..).collect();
    assert_eq!(read(Some(snmp6(&grown)), 2), ([4, 5, 6, 1, 2, 3].map(Some), vec![]));
    assert_eq!(read(Some(snmp6(&grown)), 3), ([Some(0); 6], vec![]), "the kernel says that nothing changed");
    assert_eq!(read(Some(snmp6(&all(100))), 4), ([None; 6], vec![]), "a lower value");
    // This kernel has no `Udp6InErrors`.
    let without: Vec<_> = all(100).into_iter().filter(|(name, _)| *name != "Udp6InErrors").collect();
    let one = [Some(0), None, Some(0), Some(0), Some(0), Some(0)];
    assert_eq!(read(Some(snmp6(&without)), 5), (one, vec!["udp6_in_errors".to_string()]));
    // IPv6 is off since boot: there is no file.
    assert_eq!(read(None, 6), ([None; 6], FIELDS.map(String::from).to_vec()));
    assert_eq!(read(Some(snmp6(&all(100))), 7), ([None; 6], vec![]), "the first read of the file");
}

#[test]
fn a_host_without_the_sources_lists_them_as_not_seen() {
    let t = Tree::new();
    ["cpu", "io", "memory"].iter().for_each(|name| t.remove(&format!("proc/pressure/{name}")));
    let mut c = t.collector();
    c.read(S);
    let old_kernel = c.read(2 * S);
    assert_eq!(
        old_kernel.host,
        HostCounters {
            cpu_stall_us: None,
            io_stall_us: None,
            memory_stall_us: None,
            cpu_full_stall_us: None,
            io_full_stall_us: None,
            memory_full_stall_us: None,
            ..host_change(Some(0), Some(0))
        }
    );
    let psi = ["cpu_stall_us", "io_stall_us", "memory_stall_us", "cpu_full_stall_us", "io_full_stall_us", "memory_full_stall_us"];
    assert_eq!(old_kernel.not_seen, psi);
    let mut none = Collector::new(Path::new("/nonexistent-lw-root"), vec!["eth0".into()]);
    none.read(S);
    let no_linux = none.read(2 * S);
    assert_eq!(no_linux.host, HostCounters::default());
    assert_eq!(
        no_linux.not_seen.len(),
        72,
        "the interface, 20 host sources, 38 packet counters, 9 of the CPUs and 4 of linkwatch: {:?}",
        no_linux.not_seen
    );
}
