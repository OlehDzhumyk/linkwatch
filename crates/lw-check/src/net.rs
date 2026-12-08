//! What the path checks ask the host. A test gives its own network (`fake`), so that no test
//! depends on the interfaces, the routes or the ICMP permission of the test host.

use crate::limits::PING_TIMEOUT_MS;
use crate::read_trim;
use lw_config::Config;
use lw_model::{IfaceRole, LinkState, ProbeResult};
use lw_sense::{link as sys, probe};
use std::net::IpAddr;
use std::time::Duration;

#[cfg(test)]
pub(crate) mod fake;

/// The network of the test that runs this check.
#[cfg(test)]
fn faked() -> Option<fake::FakeNet> {
    fake::FAKE_NET.try_with(Clone::clone).ok()
}

/// The monitored interfaces, as the run resolves them.
pub(crate) fn ifaces(cfg: &Config) -> Vec<(String, IfaceRole)> {
    #[cfg(test)]
    if let Some(net) = faked() {
        return net.ifaces(cfg);
    }
    lw_run::resolve_ifaces(cfg)
}

pub(crate) fn link(iface: &str) -> LinkState {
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
pub(crate) fn ping_group() -> Option<(String, u32, bool)> {
    #[cfg(test)]
    if let Some(net) = faked() {
        return net.ping_group();
    }
    let range = read_trim("/proc/sys/net/ipv4/ping_group_range")?;
    Some((range, nix::unistd::getgid().as_raw(), nix::unistd::geteuid().is_root()))
}

/// One echo to `to` through `iface`.
pub(crate) async fn ping(iface: &str, to: IpAddr) -> ProbeResult {
    #[cfg(test)]
    if let Some(net) = faked() {
        return net.ping(iface, to);
    }
    probe::icmp::ping(iface, to, Duration::from_millis(PING_TIMEOUT_MS)).await
}

/// A window with nothing to send. The counters of a test move at each read, not with time.
pub(crate) async fn pause(window: Duration) {
    #[cfg(test)]
    if faked().is_some() {
        return;
    }
    tokio::time::sleep(window).await;
}
