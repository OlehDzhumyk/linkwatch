//! The kernel device events of one source, as the events to store.

use super::limits::{BURST, BURST_MONITORED, GAP_REPORT_NS, REFILL_NS};
use super::{sys, uevent};
use crate::budget::{Bound, Budget};
use crate::model::{EventKind, HostAlertCause, HostAlertKind, UeventAction, UeventEvent, UeventSubsystem, iface_alias};
use crate::rtnl_events::Received;
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The `driver_reset` alert of a removed interface. `Gone`: the kernel gives the exact time, so the
/// analyzer uses its tight window (without a cause an outage that began seconds before counts too).
fn removed(iface: &str) -> EventKind {
    EventKind::HostAlert {
        alert: HostAlertKind::DriverReset,
        detail: format!("{iface}: the kernel removed the interface (uevent)"),
        iface: Some(iface.to_string()),
        cause: Some(HostAlertCause::Gone),
    }
}

fn bounded(burst: u32) -> Budget {
    Budget::new(Bound { burst, refill_ns: REFILL_NS, report_ns: GAP_REPORT_NS })
}

/// The mark of `lost` events over a rate bound.
fn over_bound(lost: u64) -> EventKind {
    EventKind::Uevent(UeventEvent { lost: Some(lost), ..UeventEvent::new(UeventAction::Gap, None, None) })
}

/// The kernel side of the listener: the uevent socket, or a script in a test.
pub trait Source {
    /// Waits at most the receive timeout for one datagram.
    fn receive(&mut self) -> Result<Received>;
    /// `CLOCK_MONOTONIC` in nanoseconds.
    fn now_ns(&self) -> u64;
}

/// The events of USB devices and network interfaces from one [`Source`].
pub struct Listener<S> {
    source: S,
    root: PathBuf,
    ifaces: Vec<String>,
    /// The driver of each monitored interface, read while it was there: a removed one has none.
    drivers: HashMap<String, String>,
    monitored: Budget,
    others: Budget,
}

impl<S: Source> Listener<S> {
    /// `root` is `/` in use; the drivers of the monitored `ifaces` are read from it now.
    pub fn new(source: S, root: &Path, ifaces: &[String]) -> Self {
        let mut this = Self {
            source,
            root: root.to_path_buf(),
            ifaces: ifaces.to_vec(),
            drivers: HashMap::new(),
            monitored: bounded(BURST_MONITORED),
            others: bounded(BURST),
        };
        ifaces.iter().for_each(|i| this.read_driver(i));
        this
    }

    fn read_driver(&mut self, iface: &str) {
        if let Some(name) = sys::link_name(&self.root.join("sys/class/net").join(iface).join("device/driver")) {
            self.drivers.insert(iface.to_string(), name);
        }
    }

    /// Waits for one receive and returns the events to store from it, within the rate bounds.
    pub fn next_events(&mut self) -> Result<Vec<EventKind>> {
        let received = self.source.receive()?;
        let now = self.source.now_ns();
        let mut out: Vec<EventKind> = [self.monitored.due(now), self.others.due(now)].into_iter().flatten().map(over_bound).collect();
        match received {
            Received::Datagram(d) => {
                if let Some(event) = uevent::parse(&d) {
                    self.take(event, now, &mut out);
                }
            }
            Received::Overrun if self.others.admit(now) => {
                out.push(EventKind::Uevent(UeventEvent::new(UeventAction::Gap, None, None)));
            }
            Received::Overrun | Received::Idle => {}
        }
        Ok(out)
    }

    fn take(&mut self, mut event: UeventEvent, now: u64, out: &mut Vec<EventKind>) {
        let path = event.iface.clone().filter(|i| self.ifaces.contains(i));
        let Some(iface) = path else {
            if event.iface.as_deref().is_some_and(|i| i.starts_with("veth")) {
                return;
            }
            event.iface = event.iface.map(without_mac);
            if self.others.admit(now) {
                out.push(EventKind::Uevent(event));
            }
            return;
        };
        if event.action == UeventAction::Add {
            self.read_driver(&iface);
        }
        event.driver = event.driver.or_else(|| self.drivers.get(&iface).cloned());
        if !self.monitored.admit(now) {
            return;
        }
        if event.subsystem == Some(UeventSubsystem::Net) && matches!(event.action, UeventAction::Remove | UeventAction::Unbind) {
            out.push(removed(&iface));
        }
        out.push(EventKind::Uevent(event));
    }

    /// The counts of the events that the rate bounds refused and no `gap` has counted yet.
    pub fn flush(&mut self) -> Vec<EventKind> {
        [self.monitored.flush(), self.others.flush()].into_iter().flatten().map(over_bound).collect()
    }
}

/// A predictable name made from a MAC (`enx001122334455`) gives the alias of its kind
/// (`eth-usb`, `lw_model::iface_alias`, task 0491): the name that a bundle line and a pack row of
/// the same device show.
fn without_mac(iface: String) -> String {
    iface_alias(&iface).into_owned()
}
