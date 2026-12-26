//! The link and host counters that the run reads every few seconds (task 0422).
//!
//! One reader per source: `check` calls the same readers. Everything is a small file read below a
//! `root` (`/` in use, a fake tree in tests). A source that is not there is unknown, never 0.
//! The state table of the hard cases is in the task file `tasks/0422-collect-run-counters.md`.

use crate::model::{HostCounters, LinkCounters, LinkPackets, ReaderName, RunCounters};
use crate::tx_watchdog::PathRead;
use std::path::{Path, PathBuf};

mod cpu_split;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod cpu_split_tests;
mod host;
mod irq;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod irq_tests;
mod levels;
mod link;
#[cfg(test)]
#[path = "run_counters_tests.rs"]
mod not_seen_tests;
mod own;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod own_tests;
mod psi;
// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "run_counters/sys_other.rs"]
mod sys;
mod system;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod system_tests;
#[cfg(test)]
mod tests;
mod transport;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod transport_tests;

use cpu_split::CpuRead;
use host::HostRead;
use irq::IrqRead;
pub use levels::HostLevels;
pub use link::LinkRead;
use own::OwnRead;
pub use psi::Psi;
pub use transport::SourceRead;
use transport::{PacketRead, Table, growth, outcome};

/// Reads the counters of the monitored interfaces and of the host, and keeps the read before.
pub struct Collector {
    root: PathBuf,
    ifaces: Vec<String>,
    before: Option<Reading>,
    sources: Vec<SourceRead>,
    /// `sys::BUILT`; a test can say no.
    built: bool,
}

/// The raw values of one read.
struct Reading {
    mono_ns: u64,
    /// One entry per monitored interface; None: the interface is not there.
    links: Vec<Option<LinkRead>>,
    host: HostRead,
    packets: PacketRead,
    cpu: CpuRead,
    irq: IrqRead,
    own: OwnRead,
}

impl Collector {
    pub fn new(root: impl Into<PathBuf>, ifaces: Vec<String>) -> Self {
        Self { root: root.into(), ifaces, before: None, sources: Vec::new(), built: sys::BUILT }
    }

    /// The counters at the monotonic time `mono_ns`, with the changes since the call before.
    pub fn read(&mut self, mono_ns: u64) -> RunCounters {
        let now = self.reading(mono_ns);
        let before = self.before.as_ref();
        let mut not_seen = Vec::new();
        let links = self
            .ifaces
            .iter()
            .enumerate()
            .map(|(n, iface)| {
                let old = before.and_then(|b| b.links.get(n)?.as_ref());
                let base = self.root.join("sys/class/net").join(iface);
                let link = now.links.get(n).and_then(Option::as_ref);
                let mut out = link_counters(iface, &base, link, old, &mut not_seen);
                out.packets = link.map(|link| link_packets(iface, link, before.map(|_| old), &mut not_seen));
                let same = link.zip(old).is_some_and(|(now, old)| now.ifindex == old.ifindex);
                out.interrupts = link.map(|_| now.irq.since(n, iface, before.map(|b| &b.irq), same, &mut not_seen));
                out
            })
            .collect();
        let host = host_counters(&now.host, before.map(|b| &b.host), &mut not_seen);
        // On a system without these files the group is absent and no line repeats the names: `reader_state` says
        // `not_built` one time for the run.
        let packets = self.built.then(|| Box::new(now.packets.since(before.map(|b| &b.packets), &mut not_seen)));
        let cpu = self.built.then(|| Box::new(now.cpu.since(before.map(|b| &b.cpu), &mut not_seen)));
        let own = self.built.then(|| Box::new(now.own.since(before.map(|b| &b.own), &mut not_seen)));
        let secs = before.map(|b| mono_ns.saturating_sub(b.mono_ns) as f64 / 1e9);
        self.before = Some(now);
        RunCounters { secs, links, host, packets, cpu, own, not_seen, ..Default::default() }
    }

    /// What the last read of each source of the whole host and of linkwatch itself gave, for `reader_state`.
    pub fn sources(&self) -> &[SourceRead] {
        &self.sources
    }

    /// What the last read said about the interrupts of each path, for `reader_state`.
    pub fn interrupts(&self) -> Vec<PathRead> {
        let Some(last) = &self.before else { return Vec::new() };
        self.ifaces.iter().enumerate().map(|(n, iface)| (iface.clone(), last.irq.result(n).map_err(Into::into))).collect()
    }

    /// Reads each file one time: `/proc/net/snmp` is for the host counters and for the packet counters.
    fn reading(&mut self, mono_ns: u64) -> Reading {
        let files = ["snmp", "netstat"].map(|name| sys::read(&self.root.join("proc/net").join(name)));
        let [snmp, netstat] = files.each_ref().map(|f| Table::parse(f.as_deref().unwrap_or_default()));
        let packets = PacketRead::of(&snmp, &netstat);
        let host = HostRead::read(&self.root, &snmp);
        let [snmp_file, netstat_file] = &files;
        let (cpu, cpu_sources) = CpuRead::read(&self.root);
        self.sources = vec![
            (ReaderName::ProcSnmp, outcome(snmp_file, packets.has_snmp())),
            (ReaderName::ProcNetstat, outcome(netstat_file, packets.has_netstat())),
        ];
        let (own, own_sources) = OwnRead::read(&self.root);
        self.sources.extend(cpu_sources.into_iter().chain(own_sources));
        Reading {
            mono_ns,
            links: self.ifaces.iter().map(|i| LinkRead::of(&self.root, i)).collect(),
            host,
            packets,
            cpu,
            irq: IrqRead::read(&self.root, &self.ifaces),
            own,
        }
    }
}

/// The change of a counter. A lower value (driver reload, reboot of the device) gives none.
fn change(now: Option<u64>, before: Option<u64>) -> Option<u64> {
    now?.checked_sub(before?)
}

fn link_counters(iface: &str, base: &Path, now: Option<&LinkRead>, before: Option<&LinkRead>, not_seen: &mut Vec<String>) -> LinkCounters {
    let mut out = LinkCounters { iface: iface.to_string(), ..Default::default() };
    let Some(now) = now else {
        not_seen.push(iface.to_string());
        return out;
    };
    // A new interface index is a new interface: its counters have no read before.
    let before = before.filter(|b| b.ifindex == now.ifindex);
    let mut seen = |name: &str, there: bool| {
        if !there {
            not_seen.push(format!("{iface}:{name}"));
        }
    };
    let mut counter = |name: &str, get: fn(&LinkRead) -> Option<u64>| {
        seen(name, get(now).is_some());
        change(get(now), before.and_then(get))
    };
    out.carrier_changes = counter("carrier_changes", |l| l.carrier_changes);
    out.rx_errors = counter("rx_errors", |l| l.rx_errors);
    out.tx_errors = counter("tx_errors", |l| l.tx_errors);
    out.rx_dropped = counter("rx_dropped", |l| l.rx_dropped);
    out.tx_dropped = counter("tx_dropped", |l| l.tx_dropped);
    out.rx_crc_errors = counter("rx_crc_errors", |l| l.rx_crc_errors);
    // Wi-Fi, or a cable port without carrier: the file is there, but the kernel gives -1 or an
    // error. That value is unknown, the source is not missing.
    seen("speed_mbps", now.speed_mbps.is_some() || sys::exists(&base.join("speed")));
    seen("duplex", now.duplex.is_some() || sys::exists(&base.join("duplex")));
    out.speed_mbps = now.speed_mbps;
    out.duplex = now.duplex.clone();
    out
}

/// The packets of an interface that is there. `before` None: the first read; `Some(None)`: no such interface at the
/// read before.
fn link_packets(iface: &str, now: &LinkRead, before: Option<Option<&LinkRead>>, not_seen: &mut Vec<String>) -> LinkPackets {
    // A new interface index is a new interface: its totals say nothing about the change.
    let before = before.map(|old| old.filter(|b| b.ifindex == now.ifindex));
    let mut counter = |name: &str, get: fn(&LinkRead) -> Option<u64>| {
        growth(get(now), before.map(|old| old.and_then(get)), || format!("{iface}:{name}"), not_seen)
    };
    LinkPackets { tx_packets: counter("tx_packets", |l| l.tx_packets), rx_multicast: counter("rx_multicast", |l| l.rx_multicast) }
}

fn host_counters(now: &HostRead, before: Option<&HostRead>, not_seen: &mut Vec<String>) -> HostCounters {
    let mut counter = |name: &str, get: fn(&HostRead) -> Option<u64>| {
        if get(now).is_none() {
            not_seen.push(name.to_string());
        }
        change(get(now), before.and_then(get))
    };
    let mut out = HostCounters {
        icmp_in_errors: counter("icmp_in_errors", |h| h.icmp_in_errors),
        tcp_retrans: counter("tcp_retrans", |h| h.tcp_retrans),
        udp_rcvbuf_errors: counter("udp_rcvbuf_errors", |h| h.udp_rcvbuf_errors),
        icmp6_in_errors: counter("icmp6_in_errors", |h| h.icmp6_in_errors),
        udp6_in_errors: counter("udp6_in_errors", |h| h.udp6_in_errors),
        udp6_rcvbuf_errors: counter("udp6_rcvbuf_errors", |h| h.udp6_rcvbuf_errors),
        ip6_in_discards: counter("ip6_in_discards", |h| h.ip6_in_discards),
        ip6_out_discards: counter("ip6_out_discards", |h| h.ip6_out_discards),
        ip6_out_no_routes: counter("ip6_out_no_routes", |h| h.ip6_out_no_routes),
        oom_kills: counter("oom_kills", |h| h.oom_kills),
        swap_in: counter("swap_in", |h| h.swap_in),
        swap_out: counter("swap_out", |h| h.swap_out),
        cpu_stall_us: counter("cpu_stall_us", |h| h.cpu_stall_us),
        io_stall_us: counter("io_stall_us", |h| h.io_stall_us),
        memory_stall_us: counter("memory_stall_us", |h| h.memory_stall_us),
        cpu_full_stall_us: counter("cpu_full_stall_us", |h| h.cpu_full_stall_us),
        io_full_stall_us: counter("io_full_stall_us", |h| h.io_full_stall_us),
        memory_full_stall_us: counter("memory_full_stall_us", |h| h.memory_full_stall_us),
        // The sentinels of task 0424 add their fields after this read.
        ..Default::default()
    };
    let mut per_cpu = |name: &str, get: fn(&HostRead) -> Option<&[host::CpuCount]>| {
        if get(now).is_none() {
            not_seen.push(name.to_string());
        }
        host::softnet_change(get(now), before.and_then(get))
    };
    out.softnet_dropped = per_cpu("softnet_dropped", |h| h.softnet_dropped.as_deref());
    out.softnet_time_squeeze = per_cpu("softnet_time_squeeze", |h| h.softnet_time_squeeze.as_deref());
    out
}
