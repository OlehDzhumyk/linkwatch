//! A network for tests: links, echo replies and receive counters. Nothing here touches the host.

use lw_config::Config;
use lw_model::{IfaceRole, LinkState, ProbeResult};
use lw_sense::link::Candidates;
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};

tokio::task_local! {
    /// The network of a test, for the checks that run inside its scope.
    pub(crate) static FAKE_NET: FakeNet;
}

#[derive(Default)]
struct State {
    /// No ICMP permission: every ping fails with "permission".
    denied: bool,
    /// The interfaces cannot be read, and no link.
    unread: bool,
    /// The interfaces whose link alone cannot be read.
    unread_links: Vec<String>,
    /// The interfaces without a role.
    no_role: Vec<String>,
    links: HashMap<String, LinkState>,
    /// (interface, target) that answers.
    answers: HashSet<(String, IpAddr)>,
    rx: HashMap<String, u64>,
}

#[derive(Clone, Default)]
pub(crate) struct FakeNet(Arc<Mutex<State>>);

impl FakeNet {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// An interface with a carrier, and with the address and default route that are given.
    pub(crate) fn path(self, name: &str, ipv4: Option<Ipv4Addr>, gateway: Option<Ipv4Addr>) -> Self {
        let prefix_len = ipv4.map(|_| 24);
        let link = LinkState { present: true, up: true, carrier: true, ipv4, prefix_len, gateway, ..Default::default() };
        self.state().links.insert(name.into(), link);
        self
    }

    /// `to` answers an echo that goes out through `iface`.
    pub(crate) fn answers(self, iface: &str, to: impl Into<IpAddr>) -> Self {
        self.state().answers.insert((iface.into(), to.into()));
        self
    }

    pub(crate) fn denied(self) -> Self {
        self.state().denied = true;
        self
    }

    pub(crate) fn unread(self) -> Self {
        self.state().unread = true;
        self
    }

    /// The link of `iface` cannot be read.
    pub(crate) fn unread_link(self, iface: &str) -> Self {
        self.state().unread_links.push(iface.into());
        self
    }

    /// The system does not give the role of `iface`.
    pub(crate) fn no_role(self, iface: &str) -> Self {
        self.state().no_role.push(iface.into());
        self
    }

    pub(super) fn ifaces(&self, cfg: &Config) -> Option<Candidates> {
        let state = self.state();
        let paths = cfg.interfaces.iter().map(|i| (i.name.clone(), i.role.unwrap_or(IfaceRole::Wifi))).collect();
        (!state.unread).then(|| Candidates { paths, no_role: state.no_role.clone() })
    }

    pub(super) fn link(&self, iface: &str) -> Option<LinkState> {
        let state = self.state();
        (!state.unread && !state.unread_links.iter().any(|i| i == iface)).then(|| state.links.get(iface).cloned().unwrap_or_default())
    }

    pub(super) fn rx_packets(&self, iface: &str) -> Option<u64> {
        let state = self.state();
        state.links.contains_key(iface).then(|| state.rx.get(iface).copied().unwrap_or(0))
    }

    pub(super) fn ping_group(&self) -> Option<(String, u32, bool)> {
        let range = if self.state().denied { "1 0" } else { "0 2147483647" };
        Some((range.into(), 1000, false))
    }

    pub(super) fn ping(&self, iface: &str, to: IpAddr) -> ProbeResult {
        let mut state = self.state();
        if state.denied {
            return ProbeResult::fail("permission");
        }
        if !state.answers.contains(&(iface.to_string(), to)) {
            return ProbeResult::fail("timeout");
        }
        *state.rx.entry(iface.to_string()).or_default() += 1;
        ProbeResult::ok(1.0)
    }
}
