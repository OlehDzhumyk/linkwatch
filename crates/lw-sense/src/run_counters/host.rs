//! The host counters: `/proc/net/snmp`, `/proc/net/softnet_stat`, `/proc/vmstat`, `/proc/pressure`.

use super::Psi;
use super::sys::text;
use std::path::Path;

/// The field of a `softnet_stat` line with the packets that the backlog dropped.
const SOFTNET_DROPPED: usize = 1;
/// The field with the CPU number (kernel 5.14 and later; before it, the line order is the key).
const SOFTNET_CPU: usize = 12;

/// The raw host values of one read. None: the source is not there.
#[derive(Debug, Default)]
pub(super) struct HostRead {
    pub(super) icmp_in_errors: Option<u64>,
    pub(super) tcp_retrans: Option<u64>,
    pub(super) udp_rcvbuf_errors: Option<u64>,
    /// `(cpu, dropped)`: 32-bit counters of the kernel.
    pub(super) softnet: Option<Vec<(u32, u32)>>,
    pub(super) oom_kills: Option<u64>,
    pub(super) swap_in: Option<u64>,
    pub(super) swap_out: Option<u64>,
    pub(super) cpu_stall_us: Option<u64>,
    pub(super) io_stall_us: Option<u64>,
    pub(super) memory_stall_us: Option<u64>,
}

impl HostRead {
    pub(super) fn read(root: &Path) -> Self {
        let snmp = text(&root.join("proc/net/snmp")).unwrap_or_default();
        let vmstat = text(&root.join("proc/vmstat")).unwrap_or_default();
        let stall = |name: &str| Psi::read(&root.join("proc/pressure").join(name)).and_then(|p| p.some_total_us);
        Self {
            icmp_in_errors: snmp_value(&snmp, "Icmp", "InErrors"),
            tcp_retrans: snmp_value(&snmp, "Tcp", "RetransSegs"),
            udp_rcvbuf_errors: snmp_value(&snmp, "Udp", "RcvbufErrors"),
            softnet: text(&root.join("proc/net/softnet_stat")).and_then(|t| softnet(&t)),
            oom_kills: vmstat_value(&vmstat, "oom_kill"),
            swap_in: vmstat_value(&vmstat, "pswpin"),
            swap_out: vmstat_value(&vmstat, "pswpout"),
            cpu_stall_us: stall("cpu"),
            io_stall_us: stall("io"),
            memory_stall_us: stall("memory"),
        }
    }
}

/// A value of `/proc/net/snmp`: a line of names and then a line of values for each protocol.
fn snmp_value(text: &str, protocol: &str, field: &str) -> Option<u64> {
    let mut lines = text.lines().filter_map(|l| l.strip_prefix(protocol)?.strip_prefix(':'));
    let (names, values) = (lines.next()?, lines.next()?);
    let at = names.split_whitespace().position(|n| n == field)?;
    values.split_whitespace().nth(at)?.parse().ok()
}

fn vmstat_value(text: &str, name: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(' ')?.trim().parse().ok())
}

/// One line of hexadecimal fields per CPU. None: a line that does not parse.
fn softnet(text: &str) -> Option<Vec<(u32, u32)>> {
    let line = |(n, l): (usize, &str)| {
        let fields: Vec<u32> = l.split_whitespace().map(|w| u32::from_str_radix(w, 16)).collect::<Result<_, _>>().ok()?;
        let cpu = fields.get(SOFTNET_CPU).copied().or_else(|| u32::try_from(n).ok())?;
        Some((cpu, *fields.get(SOFTNET_DROPPED)?))
    };
    let cpus: Vec<(u32, u32)> = text.lines().enumerate().map(line).collect::<Option<_>>()?;
    (!cpus.is_empty()).then_some(cpus)
}

/// The drops of all CPUs between two reads. These counters only start again at boot, so a lower
/// value is a 32-bit wrap. Another set of CPUs gives none.
pub(super) fn softnet_change(now: Option<&[(u32, u32)]>, before: Option<&[(u32, u32)]>) -> Option<u64> {
    let (now, before) = (now?, before?);
    let same = now.len() == before.len() && now.iter().zip(before).all(|(a, b)| a.0 == b.0);
    same.then(|| now.iter().zip(before).map(|(a, b)| u64::from(a.1.wrapping_sub(b.1))).sum())
}
