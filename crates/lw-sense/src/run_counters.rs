//! The link and host counters that the run reads every few seconds (task 0422).
//!
//! One reader per source: `check` calls the same readers. Everything is a small file read below a
//! `root` (`/` in use, a fake tree in tests). A source that is not there is unknown, never 0.
//! The state table of the hard cases is in the task file `tasks/0422-collect-run-counters.md`.

use crate::model::{HostCounters, LinkCounters, RunCounters};
use std::path::{Path, PathBuf};

mod host;
mod link;
#[cfg(test)]
#[path = "run_counters_tests.rs"]
mod not_seen_tests;
mod psi;
// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "run_counters/sys_other.rs"]
mod sys;
#[cfg(test)]
mod tests;

use host::HostRead;
pub use link::LinkRead;
pub use psi::Psi;

/// Reads the counters of the monitored interfaces and of the host, and keeps the read before.
pub struct Collector {
    root: PathBuf,
    ifaces: Vec<String>,
    before: Option<Reading>,
}

/// The raw values of one read.
struct Reading {
    mono_ns: u64,
    /// One entry per monitored interface; None: the interface is not there.
    links: Vec<Option<LinkRead>>,
    host: HostRead,
}

impl Collector {
    pub fn new(root: impl Into<PathBuf>, ifaces: Vec<String>) -> Self {
        Self { root: root.into(), ifaces, before: None }
    }

    /// The counters at the monotonic time `mono_ns`, with the changes since the call before.
    pub fn read(&mut self, mono_ns: u64) -> RunCounters {
        let now =
            Reading { mono_ns, links: self.ifaces.iter().map(|i| LinkRead::of(&self.root, i)).collect(), host: HostRead::read(&self.root) };
        let before = self.before.as_ref();
        let mut not_seen = Vec::new();
        let links = self
            .ifaces
            .iter()
            .enumerate()
            .map(|(n, iface)| {
                let old = before.and_then(|b| b.links.get(n)?.as_ref());
                let base = self.root.join("sys/class/net").join(iface);
                link_counters(iface, &base, now.links.get(n).and_then(Option::as_ref), old, &mut not_seen)
            })
            .collect();
        let host = host_counters(&now.host, before.map(|b| &b.host), &mut not_seen);
        let secs = before.map(|b| mono_ns.saturating_sub(b.mono_ns) as f64 / 1e9);
        self.before = Some(now);
        RunCounters { secs, links, host, not_seen }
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
