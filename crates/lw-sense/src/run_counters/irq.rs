//! The interrupts of each measured adapter (task 0684): the lines of `/proc/interrupts` that are certainly its own.
//!
//! A line is that of the adapter when its number is in `device/msi_irqs` of the interface, or else when its only driver
//! name is the name of the interface, alone or with a queue (`eth0`, `eth0-rx-1`). A line that devices share says nothing
//! about one of them. `lan-2` can be a queue of `lan` or another interface: when this host has both, the line is of
//! neither, and the sum of each of them is not known. An interface without `device` (veth, bridge) has no interrupts: in a
//! container the line `eth0` can be that of the computer.
//!
//! | Case | Stored | `not_seen` |
//! |---|---|---|
//! | First read | `count` 0 | - |
//! | More interrupts | `count`, and the CPU with the most | - |
//! | The same | an empty group | - |
//! | No `device`, no line of the adapter, one that another interface can also own, or no file | an empty group | `<iface>:interrupts` |
//! | Other lines, other CPUs, another adapter, or a lower counter | an empty group | `<iface>:interrupts` |
//! | No such interface now | no group | `<iface>` |

use super::cpu_split::busiest;
use super::sys;
use super::transport::{kept, outcome};
use crate::model::LinkInterrupts;
use std::collections::HashSet;
use std::io;
use std::path::Path;

/// The parts of a queue name after the name of the interface: `eth0-rx-1`, `eth0:tx`, `eth0_g0_rx`.
const QUEUE_MARKS: [char; 3] = ['-', ':', '_'];

/// The lines of one adapter: the number of the interrupt, and its count on each CPU that is on.
type Lines = Vec<(u32, Vec<u64>)>;

/// One read of `/proc/interrupts` for the measured interfaces.
#[derive(Debug, Default)]
pub(super) struct IrqRead {
    /// The CPUs of the title.
    cpus: Vec<u32>,
    /// One entry per interface, in the order of the collector.
    adapters: Vec<Result<Lines, io::ErrorKind>>,
}

impl IrqRead {
    pub(super) fn read(root: &Path, ifaces: &[String]) -> Self {
        let file = sys::read(&root.join("proc/interrupts"));
        let table = parse(file.as_deref().unwrap_or_default());
        let understood = outcome(&file, table.is_some());
        let (cpus, rows) = table.unwrap_or_default();
        let of_host = sys::names(&root.join("sys/class/net")).map_err(|e| e.kind());
        let lines = |iface: &String| {
            understood?;
            let of_device = sys::names(&root.join("sys/class/net").join(iface).join("device/msi_irqs")).unwrap_or_default();
            let of_device: HashSet<u32> = of_device.iter().filter_map(|n| n.parse().ok()).collect();
            let pick =
                |mine: &dyn Fn(&Row) -> bool| -> Lines { rows.iter().filter(|r| mine(r)).map(|r| (r.irq, r.counts.clone())).collect() };
            let found = Some(pick(&|r| of_device.contains(&r.irq))).filter(|l| !l.is_empty());
            if let Some(found) = found {
                return Ok(found);
            }
            let others = of_host.as_ref().map_err(|e| *e)?;
            if !sys::exists(&root.join("sys/class/net").join(iface).join("device")) {
                return Err(io::ErrorKind::NotFound);
            }
            let shared = |r: &Row| others.iter().any(|o| o != iface && r.can_be_of(o));
            if rows.iter().any(|r| r.can_be_of(iface) && shared(r)) {
                return Err(io::ErrorKind::NotFound);
            }
            let found = pick(&|r| r.can_be_of(iface));
            if found.is_empty() { Err(io::ErrorKind::NotFound) } else { Ok(found) }
        };
        let adapters = ifaces.iter().map(lines).collect();
        Self { cpus, adapters }
    }

    /// What the read gave for the interface number `n`.
    pub(super) fn result(&self, n: usize) -> Result<(), io::ErrorKind> {
        self.lines(n).map(|_| ())
    }

    fn lines(&self, n: usize) -> Result<&Lines, io::ErrorKind> {
        self.adapters.get(n).ok_or(io::ErrorKind::NotFound)?.as_ref().map_err(|e| *e)
    }

    /// The interrupts of the interface number `n` since `before`. None: this is the first read. `same`: the interface was
    /// there at the read before, with the same index.
    pub(super) fn since(&self, n: usize, iface: &str, before: Option<&Self>, same: bool, not_seen: &mut Vec<String>) -> LinkInterrupts {
        let now = self.lines(n).ok();
        let counts = match before {
            None => now.map(|_| Vec::new()),
            Some(b) => now.zip(b.lines(n).ok()).filter(|_| same && self.cpus == b.cpus).and_then(|(now, b)| between(now, b)),
        };
        let grew = counts.map(|c| busiest(&c));
        let top = grew.and_then(|(_, top)| top);
        LinkInterrupts {
            count: kept(grew.map(|(sum, _)| sum), before.is_none(), || format!("{iface}:interrupts"), not_seen),
            busiest_cpu: top.and_then(|(at, _)| self.cpus.get(at).copied()),
            busiest_pct: top.map(|(_, pct)| pct),
        }
    }
}

/// The growth on each CPU. None: other interrupts, or one that counts from the start again.
fn between(now: &Lines, before: &Lines) -> Option<Vec<u64>> {
    if now.len() != before.len() {
        return None;
    }
    let mut out = vec![0; now.first()?.1.len()];
    for ((irq, now), (irq_before, before)) in now.iter().zip(before) {
        if irq != irq_before {
            return None;
        }
        for (sum, (a, b)) in out.iter_mut().zip(now.iter().zip(before)) {
            *sum += a.checked_sub(*b)?;
        }
    }
    Some(out)
}

/// A line of a device: `  45:   1   2   PCI-MSIX-0000:01:00.0   0-edge   eth0-rx-0`.
struct Row {
    irq: u32,
    counts: Vec<u64>,
    /// The controller, its own number and the names that the drivers gave. Never stored.
    text: String,
}

impl Row {
    /// The only driver name is `iface`, alone or with an ending that looks like a queue.
    fn can_be_of(&self, iface: &str) -> bool {
        // Two drivers on one line are in a list with `, `. The words before the last one are of the controller.
        let named = |w: &str| w.strip_prefix(iface).is_some_and(|rest| rest.is_empty() || rest.starts_with(QUEUE_MARKS));
        !self.text.contains(", ") && self.text.split_whitespace().last().is_some_and(named)
    }
}

/// The CPUs of the title, and the lines with a number. None: no title. The lines with a word (`LOC`, `NMI`) are of the CPU.
fn parse(text: &str) -> Option<(Vec<u32>, Vec<Row>)> {
    let mut lines = text.lines();
    let cpus: Vec<u32> = lines.next()?.split_whitespace().map(|w| w.strip_prefix("CPU")?.parse().ok()).collect::<Option<_>>()?;
    if cpus.is_empty() {
        return None;
    }
    let row = |line: &str| {
        let (irq, rest) = line.split_once(':')?;
        let mut words = rest.split_whitespace();
        let counts: Vec<u64> = words.by_ref().take(cpus.len()).map(str::parse).collect::<Result<_, _>>().ok()?;
        let text = words.collect::<Vec<_>>().join(" ");
        (counts.len() == cpus.len()).then_some(Row { irq: irq.trim().parse().ok()?, counts, text })
    };
    let rows = lines.filter_map(row).collect();
    Some((cpus, rows))
}
