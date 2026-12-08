//! The kernel device events of one source, as the events to store.

use super::budget::Budget;
use super::limits::{BURST, BURST_MONITORED};
use super::uevent;
use crate::model::{EventKind, HostAlertCause, HostAlertKind, UeventAction, UeventEvent, UeventSubsystem};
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
            monitored: Budget::new(BURST_MONITORED),
            others: Budget::new(BURST),
        };
        ifaces.iter().for_each(|i| this.read_driver(i));
        this
    }

    fn read_driver(&mut self, iface: &str) {
        let link = std::fs::read_link(self.root.join("sys/class/net").join(iface).join("device/driver"));
        if let Some(name) = link.ok().and_then(|l| Some(l.file_name()?.to_str()?.to_string())) {
            self.drivers.insert(iface.to_string(), name);
        }
    }

    /// Waits for one receive and returns the events to store from it, within the rate bounds.
    pub fn next_events(&mut self) -> Result<Vec<EventKind>> {
        let received = self.source.receive()?;
        let now = self.source.now_ns();
        let mut out: Vec<EventKind> =
            [self.monitored.due(now), self.others.due(now)].into_iter().flatten().map(EventKind::Uevent).collect();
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
        [self.monitored.flush(), self.others.flush()].into_iter().flatten().map(EventKind::Uevent).collect()
    }
}

/// A predictable name made from a MAC (`enx001122334455`) gives only its prefix.
fn without_mac(iface: String) -> String {
    for prefix in ["enx", "wlx", "wwx"] {
        if iface.strip_prefix(prefix).is_some_and(|rest| rest.len() == 12 && rest.bytes().all(|b| b.is_ascii_hexdigit())) {
            return prefix.to_string();
        }
    }
    iface
}
