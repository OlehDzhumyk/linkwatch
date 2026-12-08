//! The run-time watch of the target network (task 0442, docs/design/target-network.md §5).
//! `TargetWatch` is a pure state machine: it holds the target of each path and counts `Different`
//! reads in a row. The rule "same network" is `lw_core::target_network`; this file only counts.

use crate::model::{NetworkChange, PathTarget, TargetMatch, TargetStep};
use lw_core::limits::CONFIRM_READS;
use lw_core::target_network::{fill, same_target};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// One observation of one path, sent by the tasks that already read the network.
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
#[derive(Debug)]
pub(crate) struct TargetWatch {
    paths: Vec<Watched>,
    /// A change was given: the session ends, so no second one.
    done: bool,
}

/// One path: its target, the newest view of each field, and the `Different` reads in a row.
#[derive(Debug)]
struct Watched {
    target: PathTarget,
    view: PathTarget,
    streak: u32,
}

impl TargetWatch {
    pub(crate) fn new(targets: Vec<PathTarget>) -> Self {
        let paths = targets
            .into_iter()
            .map(|target| {
                let view = PathTarget { gateway_ip: None, gateway_mac: None, subnet: None, ssid: None, ..target.clone() };
                Watched { target, view, streak: 0 }
            })
            .collect();
        Self { paths, done: false }
    }

    /// Takes one observation. Returns the change once, when a path is confirmed on another network.
    /// A path that is not in the targets is not compared.
    pub(crate) fn observe(&mut self, obs: Observation) -> Option<NetworkChange> {
        if self.done {
            return None;
        }
        let (iface, read) = match obs {
            Observation::Ssid { iface, ssid } => {
                self.path(&iface)?.view.ssid = ssid;
                return None;
            }
            Observation::Gateway { iface, ip, mac, subnet } => {
                let w = self.path(&iface)?;
                (w.view.gateway_ip, w.view.gateway_mac, w.view.subnet) = (ip, mac, subnet);
                let read = w.read();
                (iface, read)
            }
        };
        let step = read?;
        self.done = true;
        Some(NetworkChange { iface, step })
    }

    fn path(&mut self, iface: &str) -> Option<&mut Watched> {
        self.paths.iter_mut().find(|w| w.target.iface == iface)
    }
}

impl Watched {
    /// One read of the rule. `Different` counts; `CONFIRM_READS` in a row confirm. `Same` resets the
    /// count. `Unknown` counts nothing and resets nothing (a path down is an outage, not a change).
    /// A read that is not `Different` fills the empty fields of the target, but not while a change
    /// is pending: the fields of the other network must not enter the target.
    fn read(&mut self) -> Option<TargetStep> {
        match same_target(&self.target, &self.view) {
            TargetMatch::Different(step) => {
                self.streak += 1;
                return (self.streak >= CONFIRM_READS).then_some(step);
            }
            TargetMatch::Same(_) => self.streak = 0,
            TargetMatch::Unknown => {}
        }
        if self.streak == 0 {
            fill(&mut self.target, &self.view);
        }
        None
    }
}

/// The observation queue of the current session's watch. `run_session` puts it here; tests take it
/// to feed observations to a running monitor.
#[derive(Clone, Default)]
pub(crate) struct WatchTap(Arc<Mutex<Option<mpsc::Sender<Observation>>>>);

impl WatchTap {
    pub(crate) fn set(&self, tx: mpsc::Sender<Observation>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    }

    #[cfg(test)]
    pub(crate) fn get(&self) -> Option<mpsc::Sender<Observation>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub(crate) mod read;
pub(crate) mod task;
#[cfg(test)]
mod tests;
