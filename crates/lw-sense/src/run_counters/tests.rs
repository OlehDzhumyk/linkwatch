use super::*;
use crate::model::{HostCounters, LinkCounters};
use std::path::Path;

const S: u64 = 1_000_000_000;

/// A fake `/` with one interface `eth0` and every source of the host.
struct Tree(PathBuf);

impl Tree {
    fn new() -> Self {
        let t = Tree(std::env::temp_dir().join(format!("lw-sense-run-counters-{}", uuid::Uuid::new_v4())));
        t.link(2, 5);
        t.host(100, &[(0, 7), (1, 0)]);
        t
    }

    fn put(&self, path: &str, text: &str) {
        let p = self.0.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn remove(&self, path: &str) {
        let p = self.0.join(path);
        if p.is_dir() { std::fs::remove_dir_all(p).unwrap() } else { std::fs::remove_file(p).unwrap() }
    }

    /// `eth0` with the interface index `ifindex`; every counter has the value `n`.
    fn link(&self, ifindex: u64, n: u64) {
        let base = "sys/class/net/eth0";
        self.put(&format!("{base}/ifindex"), &format!("{ifindex}\n"));
        self.put(&format!("{base}/carrier_changes"), &format!("{n}\n"));
        self.put(&format!("{base}/speed"), "1000\n");
        self.put(&format!("{base}/duplex"), "full\n");
        for name in ["rx_errors", "tx_errors", "rx_dropped", "tx_dropped", "rx_crc_errors", "rx_frame_errors"] {
            self.put(&format!("{base}/statistics/{name}"), &format!("{n}\n"));
        }
    }

    /// Every host counter has the value `n`; `softnet` is `(cpu, dropped)`.
    fn host(&self, n: u64, softnet: &[(u32, u32)]) {
        self.put(
            "proc/net/snmp",
            &format!(
                "Icmp: InMsgs InErrors\nIcmp: 9 {n}\nTcp: MaxConn RetransSegs\nTcp: -1 {n}\n\
                 Udp: InDatagrams RcvbufErrors\nUdp: 9 {n}\nUdpLite: InDatagrams RcvbufErrors\nUdpLite: 0 0\n"
            ),
        );
        let line = |(cpu, d): &(u32, u32)| format!("00000010 {d:08x} 00000000 0 0 0 0 0 0 0 0 0 {cpu:08x} 0 0\n");
        self.put("proc/net/softnet_stat", &softnet.iter().map(line).collect::<String>());
        self.put("proc/vmstat", &format!("nr_free_pages 4\npswpin {n}\npswpout {n}\noom_kill {n}\n"));
        for name in ["cpu", "io", "memory"] {
            self.put(
                &format!("proc/pressure/{name}"),
                &format!("some avg10=0.00 avg60=0.00 avg300=0.00 total={n}\nfull avg10=0.00 avg60=0.00 avg300=0.00 total=0\n"),
            );
        }
    }

    fn collector(&self) -> Collector {
        Collector::new(&self.0, vec!["eth0".into()])
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn eth0(c: &RunCounters) -> LinkCounters {
    c.links.first().cloned().unwrap_or_default()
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
    }
}

/// Every counter of the host has the change `d`, and softnet the change `softnet`.
fn host_change(d: Option<u64>, softnet: Option<u64>) -> HostCounters {
    HostCounters {
        icmp_in_errors: d,
        tcp_retrans: d,
        udp_rcvbuf_errors: d,
        softnet_dropped: softnet,
        oom_kills: d,
        swap_in: d,
        swap_out: d,
        cpu_stall_us: d,
        io_stall_us: d,
        memory_stall_us: d,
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

#[test]
fn a_host_without_the_sources_lists_them_as_not_seen() {
    let t = Tree::new();
    t.remove("proc/pressure");
    let mut c = t.collector();
    c.read(S);
    let old_kernel = c.read(2 * S);
    assert_eq!(
        old_kernel.host,
        HostCounters { cpu_stall_us: None, io_stall_us: None, memory_stall_us: None, ..host_change(Some(0), Some(0)) }
    );
    assert_eq!(old_kernel.not_seen, ["cpu_stall_us", "io_stall_us", "memory_stall_us"]);
    let mut none = Collector::new(Path::new("/nonexistent-lw-root"), vec!["eth0".into()]);
    none.read(S);
    let no_linux = none.read(2 * S);
    assert_eq!(no_linux.host, HostCounters::default());
    assert_eq!(no_linux.not_seen.len(), 11, "the interface and 10 host sources: {:?}", no_linux.not_seen);
}
