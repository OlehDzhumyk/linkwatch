//! The run-time watch of the target network (task 0442, docs/design/target-network.md §5).
//! `TargetWatch` is a pure state machine: it holds the target of each path and counts `Different`
//! reads in a row. The rule "same network" is `lw_core::target_network`; this file only counts.

use crate::model::{NetworkChange, PathTarget};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// One observation of one path, sent by the tasks that already read the network.
#[cfg_attr(not(test), expect(dead_code, reason = "stub of round 2 item 1; items 3-5 use it"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Observation {
    /// The gateway read of `security_loop` (every 5 s). It is one read of the rule. A path down
    /// sends a read with no fields.
    Gateway { iface: String, ip: Option<IpAddr>, mac: Option<String>, subnet: Option<String> },
    /// The SSID from the Wi-Fi station poll. It updates the view of the path and is not a read:
    /// the poll can run more often than the gateway read, and a flap must not count twice.
    Ssid { iface: String, ssid: Option<String> },
}

/// The targets of all paths of one session and the count of `Different` reads of each.
#[cfg_attr(not(test), expect(dead_code, reason = "stub of round 2 item 1; items 3-5 use it"))]
#[derive(Debug)]
pub(crate) struct TargetWatch {}

#[cfg_attr(not(test), expect(dead_code, reason = "stub of round 2 item 1; items 3-5 use it"))]
impl TargetWatch {
    pub(crate) fn new(_targets: Vec<PathTarget>) -> Self {
        Self {}
    }

    /// Takes one observation. Returns the change once, when a path is confirmed on another network.
    pub(crate) fn observe(&mut self, _obs: Observation) -> Option<NetworkChange> {
        None
    }
}

/// The observation queue of the current session's watch. `run_session` puts it here; tests take it
/// to feed observations to a running monitor.
#[cfg_attr(not(test), expect(dead_code, reason = "stub of round 2 item 1; items 3-5 use it"))]
#[derive(Clone, Default)]
pub(crate) struct WatchTap(Arc<Mutex<Option<mpsc::Sender<Observation>>>>);

impl WatchTap {
    #[cfg(test)]
    pub(crate) fn get(&self) -> Option<mpsc::Sender<Observation>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub(crate) mod read;
#[cfg(test)]
mod tests;
