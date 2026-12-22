//! The run-time watch of the target network (task 0442, docs/design/target-network.md §5).
//! `TargetWatch` is a pure state machine: it holds the target of each path and counts `Different`
//! reads in a row. The rule "same network" is `lw_core::target_network`; this file only counts.

use crate::model::{IfaceRole, NetworkChange, PathTarget, TargetMatch, TargetStep, mac_octets};
use lw_core::limits::CONFIRM_READS;
use lw_core::target_network::{fill, same_target};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// One observation: the network of one path read now, by `security_loop` every 5 s. The gateway
/// fields and the SSID are read at the same moment, so each read compares current values (review r2
/// f1). A path down, or a field that could not be read, has no value: it is `Unknown` for its step.
pub(crate) type Observation = PathTarget;

/// The targets of all paths of one session and the count of `Different` reads of each.
#[derive(Debug)]
pub(crate) struct TargetWatch {
    paths: Vec<Watched>,
    /// A change was given: the session ends, so no second one.
    done: bool,
    /// A read filled a field of a target since the last [`TargetWatch::take_filled`].
    filled: bool,
}

/// One path: its target and the `Different` reads in a row.
#[derive(Debug)]
struct Watched {
    target: PathTarget,
    streak: u32,
}

impl TargetWatch {
    pub(crate) fn new(targets: Vec<PathTarget>) -> Self {
        let paths = targets.into_iter().map(|target| Watched { target, streak: 0 }).collect();
        Self { paths, done: false, filled: false }
    }

    /// Takes one read. Returns the change once, when a path is confirmed on another network. The
    /// first read of a path that is not in the targets (a path added during the run, task 0457)
    /// becomes its target: a fill, never a change, as the read at the start of a session.
    pub(crate) fn observe(&mut self, now: Observation) -> Option<NetworkChange> {
        if self.done {
            return None;
        }
        let Some(path) = self.paths.iter_mut().find(|w| w.target.iface == now.iface) else {
            self.paths.push(Watched { target: now, streak: 0 });
            self.filled = true;
            return None;
        };
        let (step, filled) = path.read(&now);
        self.filled |= filled;
        let step = step?;
        self.done = true;
        Some(NetworkChange { iface: now.iface, step })
    }

    /// Whether the gateway/DHCP check runs on read `now` (task 0498): the read is on the LAN of the
    /// session target of its path. The check is skipped on another network, because the watch
    /// splits the session there. A path not in the targets yet is skipped: its first read becomes
    /// the target, and its next read is checked.
    pub(crate) fn on_session_lan(&self, now: &Observation) -> bool {
        self.paths.iter().find(|w| w.target.iface == now.iface).is_some_and(|w| on_lan(&w.target, now))
    }

    /// The targets of all paths, once after reads filled a field of any of them.
    pub(crate) fn take_filled(&mut self) -> Option<Vec<PathTarget>> {
        std::mem::take(&mut self.filled).then(|| self.paths.iter().map(|w| w.target.clone()).collect())
    }
}

impl Watched {
    /// One read of the rule. `Different` counts; `CONFIRM_READS` in a row confirm. `Same` resets the
    /// count. `Unknown` counts nothing and resets nothing (a path down is an outage, not a change).
    /// A read that is not `Different` fills the empty fields of the target, but not while a change
    /// is pending: the fields of the other network must not enter the target. Returns the confirmed
    /// step, and whether this read filled a field.
    fn read(&mut self, now: &PathTarget) -> (Option<TargetStep>, bool) {
        match same_target(&self.target, now) {
            TargetMatch::Different(step) => {
                self.streak += 1;
                return ((self.streak >= CONFIRM_READS).then_some(step), false);
            }
            TargetMatch::Same(_) => self.streak = 0,
            TargetMatch::Unknown => {}
        }
        (None, self.streak == 0 && fill(&mut self.target, now))
    }
}

/// The rule of [`TargetWatch::on_session_lan`] for one path:
/// - `Same`: yes.
/// - `Different` with the subnet of the target and, on Wi-Fi, its SSID (both known): yes. It is the
///   same L2 segment, so a new gateway or DHCP server there is not a move to another router: a rogue
///   DHCP server that gives its own address as the gateway (review 0498 r1 f1). Accepted cost: a
///   router swap that keeps the subnet alerts too, as `gateway_mac_change` does. A Wi-Fi target
///   with no SSID (never read) uses the subnet alone (review 0498 r2 f2); a target with an SSID and
///   a read without one is skipped.
/// - `Unknown` when neither the target nor the read has a gateway IP or MAC, on the subnet of the
///   target: yes. Such a path can never decide, and its DHCP server must still be checked (review
///   0498 r1 f3); on another subnet it is another LAN (review 0498 r2 f1).
/// - Else no: another subnet, or a read that says nothing (a path down, IPv6 against IPv4).
fn on_lan(target: &PathTarget, now: &PathTarget) -> bool {
    let same_subnet = same_known(target.subnet.as_deref(), now.subnet.as_deref());
    match same_target(target, now) {
        TargetMatch::Same(_) => true,
        TargetMatch::Different(_) => {
            let ssid = target.ssid.as_deref();
            same_subnet && (target.role != IfaceRole::Wifi || !known(ssid) || same_known(ssid, now.ssid.as_deref()))
        }
        TargetMatch::Unknown => same_subnet && no_gateway(target) && no_gateway(now),
    }
}

/// Known: there and not empty.
fn known(a: Option<&str>) -> bool {
    a.is_some_and(|x| !x.trim().is_empty())
}

/// Both values known and equal.
fn same_known(a: Option<&str>, b: Option<&str>) -> bool {
    known(a) && a.map(str::trim) == b.map(str::trim)
}

fn no_gateway(t: &PathTarget) -> bool {
    t.gateway_ip.is_none() && t.gateway_mac.as_deref().and_then(mac_octets).is_none()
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
