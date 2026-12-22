//! What the path checks ask the host. A test gives its own network (`fake`), so that no test
//! depends on the interfaces, the routes or the ICMP permission of the test host.

use crate::limits::PING_TIMEOUT_MS;
use lw_config::Config;
use lw_model::{LinkState, ProbeResult};
use lw_sense::link::Candidates;
use lw_sense::{link as sys, probe};
use std::net::IpAddr;
use std::time::Duration;

#[cfg(test)]
pub(crate) mod fake;

/// The ping group of this host: a Linux module; another OS has no such setting.
#[cfg(target_os = "linux")]
#[path = "net/ping_group_linux.rs"]
mod ping_group_os;
#[cfg(not(target_os = "linux"))]
#[path = "net/ping_group_other.rs"]
mod ping_group_os;

/// The network of the test that runs this check.
#[cfg(test)]
fn faked() -> Option<fake::FakeNet> {
    fake::FAKE_NET.try_with(Clone::clone).ok()
}

/// The monitored interfaces, as the run finds them. None: they were not read.
pub(crate) fn ifaces(cfg: &Config) -> Option<Candidates> {
    #[cfg(test)]
    if let Some(net) = faked() {
        return net.ifaces(cfg);
    }
    lw_run::find_ifaces(cfg)
}

/// The link of `iface`. None: it was not read, which is not "not present".
pub(crate) fn link(iface: &str) -> Option<LinkState> {
    #[cfg(test)]
    if let Some(net) = faked() {
        return net.link(iface);
    }
    sys::read(iface)
}

/// Packets received on `iface` since boot.
pub(crate) fn rx_packets(iface: &str) -> Option<u64> {
    #[cfg(test)]
    if let Some(net) = faked() {
        return net.rx_packets(iface);
    }
    sys::rx_packets(iface)
}

/// `net.ipv4.ping_group_range`, the group of this process, and whether it is root.
/// `None` when the host has no such setting (another OS than Linux).
pub(crate) fn ping_group() -> Option<(String, u32, bool)> {
    #[cfg(test)]
    if let Some(net) = faked() {
        return net.ping_group();
    }
    ping_group_os::read()
}

/// One echo to `to` through `iface`.
pub(crate) async fn ping(iface: &str, to: IpAddr) -> ProbeResult {
    #[cfg(test)]
    if let Some(net) = faked() {
        return net.ping(iface, to);
    }
    probe::icmp::ping(iface, to, Duration::from_millis(PING_TIMEOUT_MS)).await
}
