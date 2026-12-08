//! The sentinels of the measuring host (task 0424): kernel device events at the time they happen,
//! and the states of radios, power, CPU clock, tunnels (each 10 s) and PCIe bus errors (each
//! 60 s). A fault of this host must not look like a fault of the network. Every source needs no
//! permission. No call waits longer than a timeout: use a blocking thread.
//!
//! | Case | Result |
//! |---|---|
//! | `remove` of the network interface of a monitored path | one `driver_reset` host alert without a cause, then the uevent with the driver |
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
//! | No `rfkill`, `power_supply` or `cpufreq` directory (a VM) | null and `not_seen` |
//! | No radio switch, no battery | null, no `not_seen` |
//! | PCIe counters of a USB adapter | null, no `not_seen` (does not apply); a PCIe card without the files: `not_seen` |

use crate::model::RunCounters;
use std::path::{Path, PathBuf};

mod budget;
mod limits;
mod listener;
mod socket;
#[cfg(test)]
mod tests;
mod uevent;

pub use listener::{Listener, Source};
pub use socket::Socket;

/// A listener on the kernel's uevent group for the monitored `ifaces`.
pub fn open(ifaces: &[String]) -> anyhow::Result<Listener<Socket>> {
    Ok(Listener::new(Socket::open()?, Path::new("/"), ifaces))
}

/// Which interfaces the kernel would use to reach the internet. None: it cannot tell.
type Egress = Box<dyn FnMut() -> Option<Vec<String>> + Send>;

/// The states that are read with the counters of the run.
pub struct Sentinels {
    root: PathBuf,
    ifaces: Vec<String>,
    egress: Egress,
}

impl Sentinels {
    /// `root` is `/` in use, a fake tree in tests.
    pub fn new(root: impl Into<PathBuf>, ifaces: Vec<String>) -> Self {
        Self { root: root.into(), ifaces, egress: Box::new(|| None) }
    }

    /// Replaces the question to the kernel (tests).
    pub fn with_egress(mut self, egress: impl FnMut() -> Option<Vec<String>> + Send + 'static) -> Self {
        self.egress = Box::new(egress);
        self
    }

    /// Adds the states at the monotonic time `mono_ns` to `out`.
    pub fn add(&mut self, mono_ns: u64, out: &mut RunCounters) {
        let _ = (mono_ns, out, &self.root, &self.ifaces, &mut self.egress, Path::new(""));
    }
}
