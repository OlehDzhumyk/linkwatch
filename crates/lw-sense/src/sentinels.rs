//! The sentinels of the measuring host (task 0424): kernel device events at the time they happen,
//! and the states of radios, power, CPU clock, tunnels (each 10 s) and PCIe bus errors (each
//! 60 s). A fault of this host must not look like a fault of the network. Every source needs no
//! permission. No call waits longer than a timeout: use a blocking thread.
//!
//! | Case | Result |
//! |---|---|
//! | `remove` of the network interface of a monitored path | one `driver_reset` host alert with cause `gone` (exact time), then the uevent with the driver |
//! | `remove` of another interface; any USB event | the uevent only |
//! | One re-plug: this alert, and the alert of the tick (`link::IfindexWatch`, `gone` or `index_change`) | two alerts. The analyzer counts one reset for a run: the earliest, which is this one (the kernel's time) |
//! | `remove`, then `add` within 1 s | both uevents, one alert; the driver is read again at the `add` |
//! | Many events at once (a USB hub) | `limits::BURST` stored, then one each `REFILL_NS`; the rest are counted in a `gap` with `lost`. Monitored interfaces have a bound of their own |
//! | `veth` pair of a container that is not monitored | dropped |
//! | A name made from a MAC (`enx…`, `wlx…`) of an interface that is not monitored | the prefix only |
//! | Socket buffer overflow (`ENOBUFS`) | `gap` without a count |
//! | The socket cannot open, or a receive fails | `not_seen` once (a failed open) or `gap`; a new try each 60 s (the run task) |
//! | A VPN that comes up and goes between two reads | `net` `add` and `remove` uevents of its interface; the states of 10 s do not see it |
//! | VPN with its default route in an own table (wg-quick) | seen: the kernel is asked which interface it would use |
//! | No `rfkill` or `power_supply` directory, no `cpufreq` or throttle counter (a VM, ARM) | null and `not_seen` |
//! | No radio switch, no battery | null, no `not_seen` |
//! | PCIe counters of a USB adapter | null, no `not_seen` (does not apply); a PCIe card without the files: `not_seen` |

use crate::model::{HostCounters, RfkillRadio, RunCounters};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

mod budget;
mod cpu;
#[cfg_attr(not(target_os = "linux"), expect(dead_code, reason = "some constants are only for the Linux socket"))]
mod limits;
mod listener;
mod pcie;
mod power;
#[cfg(test)]
mod rate_tests;
mod rfkill;
#[cfg(target_os = "linux")]
mod socket;
#[cfg(not(target_os = "linux"))]
#[path = "sentinels/socket_other.rs"]
mod socket;
// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "sentinels/sys_other.rs"]
mod sys;
#[cfg(all(test, target_os = "linux"))]
mod sys_other;
#[cfg(test)]
mod tests;
mod tunnel;
mod uevent;

pub use listener::{Listener, Source};
pub use rfkill::{Radio, radios};
pub use socket::Socket;
pub use tunnel::tunnels_up;
// The one read of power and of the VPN state, for the host sample (task 0219).
pub(crate) use power::supplies;
pub(crate) use sys::{egress, exists, link_name, text};
pub(crate) use tunnel::state as vpn_state;

/// A listener on the kernel's uevent group for the monitored `ifaces`.
pub fn open(ifaces: &[String]) -> anyhow::Result<Listener<Socket>> {
    Ok(Listener::new(Socket::open()?, Path::new("/"), ifaces))
}

/// A sysfs switch: `0` is off, another number is on.
fn flag(dir: &Path, file: &str) -> Option<bool> {
    sys::text(&dir.join(file))?.parse::<u8>().ok().map(|v| v != 0)
}

/// Which interfaces the kernel would use to reach the internet. None: it cannot tell.
type Egress = Box<dyn FnMut() -> Option<Vec<String>> + Send>;

/// The states that are read with the counters of the run.
pub struct Sentinels {
    root: PathBuf,
    ifaces: Vec<String>,
    egress: Egress,
    /// The CPU counters of the read before.
    cpu_before: Option<cpu::CpuRead>,
    /// The time of the last read of the PCIe counters, and the totals it found.
    pcie_at: Option<u64>,
    pcie_before: HashMap<String, pcie::Totals>,
}

impl Sentinels {
    /// `root` is `/` in use, a fake tree in tests.
    pub fn new(root: impl Into<PathBuf>, ifaces: Vec<String>) -> Self {
        let egress = Box::new(egress);
        Self { root: root.into(), ifaces, egress, cpu_before: None, pcie_at: None, pcie_before: HashMap::new() }
    }

    /// Replaces the question to the kernel (tests).
    pub fn with_egress(mut self, egress: impl FnMut() -> Option<Vec<String>> + Send + 'static) -> Self {
        self.egress = Box::new(egress);
        self
    }

    /// Adds the states at the monotonic time `mono_ns` to `out`.
    pub fn add(&mut self, mono_ns: u64, out: &mut RunCounters) {
        let (host, not_seen) = (&mut out.host, &mut out.not_seen);
        add_rfkill(&self.root, host, not_seen);
        add_power(&self.root, host, not_seen);
        self.add_cpu(host, not_seen);
        self.add_vpn(host, not_seen);
        self.add_pcie(mono_ns, host, not_seen);
    }

    fn add_cpu(&mut self, host: &mut HostCounters, not_seen: &mut Vec<String>) {
        let now = cpu::read(&self.root);
        let missing = [
            ("cpu_khz", now.khz.is_none()),
            ("cpu_max_khz", now.max_khz.is_none()),
            ("core_throttles", now.core_throttles.is_empty()),
            ("package_throttles", now.package_throttles.is_empty()),
        ];
        not_seen.extend(missing.iter().filter(|(_, gone)| *gone).map(|(name, _)| name.to_string()));
        (host.cpu_khz, host.cpu_max_khz) = (now.khz, now.max_khz);
        if let Some(before) = &self.cpu_before {
            host.core_throttles = cpu::most_new(&now.core_throttles, &before.core_throttles);
            host.package_throttles = cpu::most_new(&now.package_throttles, &before.package_throttles);
        }
        self.cpu_before = Some(now);
    }

    fn add_vpn(&mut self, host: &mut HostCounters, not_seen: &mut Vec<String>) {
        let Some(vpn) = vpn_state(&self.root.join("sys/class/net"), &self.ifaces, &mut *self.egress) else {
            not_seen.extend(["tunnel_up".to_string(), "vpn_active".to_string()]);
            return;
        };
        host.tunnel_up = Some(vpn.tunnel_up);
        host.vpn_active = vpn.default_route;
        if host.vpn_active.is_none() {
            not_seen.push("vpn_active".to_string());
        }
    }

    fn add_pcie(&mut self, mono_ns: u64, host: &mut HostCounters, not_seen: &mut Vec<String>) {
        if self.pcie_at.is_some_and(|at| mono_ns.saturating_sub(at) < limits::PCIE_EVERY_NS) {
            return;
        }
        self.pcie_at = Some(mono_ns);
        let cards = pcie::read(&self.root, &self.ifaces, &mut self.pcie_before, not_seen);
        host.pcie_errors = (!cards.is_empty()).then_some(cards);
    }
}

fn add_rfkill(root: &Path, host: &mut HostCounters, not_seen: &mut Vec<String>) {
    let Some(found) = radios(root) else {
        not_seen.push("rfkill".to_string());
        return;
    };
    if found.iter().any(|r| r.kind.is_empty() || r.soft.is_none() || r.hard.is_none()) {
        not_seen.push("rfkill".to_string());
    }
    let stored: Vec<RfkillRadio> = found.into_iter().map(|r| RfkillRadio { kind: r.kind, soft: r.soft, hard: r.hard }).collect();
    host.rfkill = (!stored.is_empty()).then_some(stored);
}

fn add_power(root: &Path, host: &mut HostCounters, not_seen: &mut Vec<String>) {
    let found = power::supplies(root);
    if found.as_ref().is_none_or(|(_, unread)| *unread) {
        not_seen.push("power_supply".to_string());
    }
    host.power_supplies = found.map(|(supplies, _)| supplies).filter(|s| !s.is_empty());
}
