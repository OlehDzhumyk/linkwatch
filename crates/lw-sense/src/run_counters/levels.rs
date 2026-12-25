//! The levels of the host that are read each 60 s, and the TCP settings (task 0683): the sockets, the connection
//! table of the firewall and the multicast groups. `system.rs` has the levels of task 0684, read in the same rounds.
//!
//! | Case | Stored | `not_seen` |
//! |---|---|---|
//! | Not due in this round | no group | - |
//! | Due, a value | the group with the value, 0 also | - |
//! | Due, no file, no right, or no such value | the group without the field; for `igmp` no group | the name |
//! | Settings: a value was read | the group, in this one line of the run | the names of the others |
//! | Settings: nothing was read | no group; a new try in the next round, at most `TRIES` | each name |
//! | `virtual_machine` | as the settings | its name |
//! | A system without these files (`sys::BUILT`) | no group | - |

use super::sys;
use super::system::{SystemRead, virtual_machine};
use super::transport::{SourceRead, outcome};
use crate::model::{CongestionControl, IgmpLevel, IgmpQuerier, ReaderName, RunCounters, SocketLevels, TcpSettings};
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// A level moves slowly, and one number each 60 s costs a sixth of one each 10 s (inventory, section 3).
const EVERY_NS: u64 = 60_000_000_000;
/// The tries to read a value that is read one time for a run. `reader_state` says that a reader failed only after three failed reads.
const TRIES: u8 = 3;

/// Reads the levels and the settings. It lives for the whole run: a path that joins does not start it again.
pub struct HostLevels {
    root: PathBuf,
    /// The monotonic time of the last round that was due.
    read_at: Option<u64>,
    settings_tries: u8,
    virtual_tries: u8,
    system: SystemRead,
    /// `sys::BUILT`; a test can say no.
    pub(super) built: bool,
}

impl HostLevels {
    /// `root` is `/` in use, a fake tree in tests. `data` is the folder with the sessions.
    pub fn new(root: impl Into<PathBuf>, data: impl Into<PathBuf>) -> Self {
        let system = SystemRead::new(data.into());
        Self { root: root.into(), read_at: None, settings_tries: TRIES, virtual_tries: TRIES, system, built: sys::BUILT }
    }

    /// Adds the levels at the monotonic time `mono_ns` to `out` when they are due, and gives the result of each source
    /// that it read. On a system without these files it reads nothing.
    pub fn add(&mut self, mono_ns: u64, out: &mut RunCounters) -> Vec<SourceRead> {
        if !self.built || self.read_at.is_some_and(|at| mono_ns.saturating_sub(at) < EVERY_NS) {
            return Vec::new();
        }
        self.read_at = Some(mono_ns);
        let mut sources = add_sockets(&self.root, out).to_vec();
        sources.push((ReaderName::IgmpGroups, add_igmp(&self.root, out)));
        sources.extend(self.system.add(&self.root, mono_ns, out));
        if self.settings_tries > 0 {
            let read = add_settings(&self.root, out);
            self.settings_tries = if read.is_ok() { 0 } else { self.settings_tries - 1 };
            sources.push((ReaderName::TcpSettings, read));
        }
        if self.virtual_tries > 0 {
            let read = virtual_machine(&self.root);
            self.virtual_tries = if read.is_ok() { 0 } else { self.virtual_tries - 1 };
            sources.push((ReaderName::VirtualMachine, outcome(&read, true)));
            out.virtual_machine = seen("virtual_machine", read.ok(), &mut out.not_seen);
        }
        sources
    }
}

/// Gives `value`, and puts `name` into `not_seen` when there is none.
fn seen<T>(name: &str, value: Option<T>, not_seen: &mut Vec<String>) -> Option<T> {
    if value.is_none() {
        not_seen.push(name.to_string());
    }
    value
}

/// A file with one value.
fn value<T: FromStr>(file: &Path) -> io::Result<T> {
    sys::read(file)?.trim().parse().map_err(|_| io::ErrorKind::InvalidData.into())
}

fn add_sockets(root: &Path, out: &mut RunCounters) -> [SourceRead; 2] {
    let [v4, v6] = ["sockstat", "sockstat6"].map(|name| sys::read(&root.join("proc/net").join(name)));
    let [count, max] = ["nf_conntrack_count", "nf_conntrack_max"].map(|name| value::<u64>(&root.join("proc/sys/net/netfilter").join(name)));
    let text = [&v4, &v6].map(|f| f.as_deref().unwrap_or_default());
    let mut level = |name: &str, group: &str, key: &str| {
        let found = text.iter().find_map(|t| sockstat(t, group, key));
        seen(name, found, &mut out.not_seen)
    };
    let mut levels = SocketLevels {
        sockets_used: level("sockets_used", "sockets", "used"),
        tcp_inuse: level("tcp_inuse", "TCP", "inuse"),
        tcp_orphan: level("tcp_orphan", "TCP", "orphan"),
        tcp_tw: level("tcp_tw", "TCP", "tw"),
        tcp_alloc: level("tcp_alloc", "TCP", "alloc"),
        tcp_mem_pages: level("tcp_mem_pages", "TCP", "mem"),
        udp_inuse: level("udp_inuse", "UDP", "inuse"),
        udp_mem_pages: level("udp_mem_pages", "UDP", "mem"),
        tcp6_inuse: level("tcp6_inuse", "TCP6", "inuse"),
        udp6_inuse: level("udp6_inuse", "UDP6", "inuse"),
        conntrack_count: None,
        conntrack_max: None,
    };
    let sockets = outcome(&v4, levels != SocketLevels::default());
    let conntrack = outcome(&count, true);
    levels.conntrack_count = seen("conntrack_count", count.ok(), &mut out.not_seen);
    levels.conntrack_max = seen("conntrack_max", max.ok(), &mut out.not_seen);
    out.sockets = Some(Box::new(levels));
    [(ReaderName::Sockets, sockets), (ReaderName::Conntrack, conntrack)]
}

/// The value `key` in the line `group: key value key value ...` of `sockstat`.
fn sockstat(text: &str, group: &str, key: &str) -> Option<u64> {
    let mut words = text.lines().find_map(|l| l.strip_prefix(group)?.strip_prefix(':'))?.split_whitespace();
    words.find(|w| *w == key)?;
    words.next()?.parse().ok()
}

fn add_igmp(root: &Path, out: &mut RunCounters) -> Result<(), io::ErrorKind> {
    let file = sys::read(&root.join("proc/net/igmp"));
    let text = file.as_deref().unwrap_or_default();
    for link in &mut out.links {
        // The other counters of this line did not see the interface: the line stays one statement.
        if !out.not_seen.contains(&link.iface) {
            link.igmp = seen(&format!("{}:igmp", link.iface), igmp(text, &link.iface), &mut out.not_seen);
        }
    }
    // The file has only interfaces with groups: the title alone is a good read.
    outcome(&file, text.starts_with("Idx"))
}

/// The groups of `iface`. The line `2  eth0 : 3  V3` begins an interface, each line after it that begins with a tab is
/// one group. The group lines hold addresses: they are only counted. None: the interface is not in the file, as one
/// without IPv4.
fn igmp(text: &str, iface: &str) -> Option<IgmpLevel> {
    let of_iface = |line: &str| -> Option<IgmpQuerier> {
        let (device, rest) = line.split_once(':')?;
        let mut device = device.split_whitespace();
        let index = device.next()?.parse::<u32>();
        (index.is_ok() && device.next() == Some(iface)).then(|| querier(rest.split_whitespace().nth(1)))
    };
    let mut lines = text.lines();
    let querier = lines.find_map(of_iface)?;
    let groups = lines.take_while(|l| l.starts_with(['\t', ' '])).count();
    Some(IgmpLevel { groups: u32::try_from(groups).unwrap_or(u32::MAX), querier })
}

fn querier(word: Option<&str>) -> IgmpQuerier {
    match word {
        Some("V1") => IgmpQuerier::V1,
        Some("V2") => IgmpQuerier::V2,
        Some("V3") => IgmpQuerier::V3,
        Some(_) | None => IgmpQuerier::Other,
    }
}

/// `Ok`: at least one setting was read, and the absent ones have no cause. An error is that of the first file.
fn add_settings(root: &Path, out: &mut RunCounters) -> Result<(), io::ErrorKind> {
    let file = |name: &str| root.join("proc/sys/net/ipv4").join(name);
    let congestion = value::<String>(&file("tcp_congestion_control"));
    let [rmem, wmem, mem] = ["tcp_rmem", "tcp_wmem", "tcp_mem"].map(|name| three(&sys::read(&file(name)).ok()?));
    let not_seen = &mut out.not_seen;
    let settings = TcpSettings {
        tcp_congestion: seen("tcp_congestion", congestion.as_deref().ok().map(control), not_seen),
        tcp_ecn: seen("tcp_ecn", value(&file("tcp_ecn")).ok(), not_seen),
        tcp_rmem: seen("tcp_rmem", rmem, not_seen),
        tcp_wmem: seen("tcp_wmem", wmem, not_seen),
        tcp_mem: seen("tcp_mem", mem, not_seen),
    };
    if settings == TcpSettings::default() {
        return outcome(&congestion, false);
    }
    out.tcp_settings = Some(Box::new(settings));
    Ok(())
}

/// Exactly three numbers.
fn three(text: &str) -> Option<[u64; 3]> {
    let numbers: Vec<u64> = text.split_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?;
    numbers.try_into().ok()
}

fn control(name: &str) -> CongestionControl {
    match name {
        "cubic" => CongestionControl::Cubic,
        "bbr" => CongestionControl::Bbr,
        "reno" => CongestionControl::Reno,
        "dctcp" => CongestionControl::Dctcp,
        "westwood" => CongestionControl::Westwood,
        "htcp" => CongestionControl::Htcp,
        "vegas" => CongestionControl::Vegas,
        _ => CongestionControl::Other,
    }
}
