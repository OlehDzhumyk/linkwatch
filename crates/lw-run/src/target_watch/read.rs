//! How the network of a path is read. The start target, the 5 s gateway read and `check` use the
//! same fields, so the start rule and the watch compare like with like.

use crate::config::Config;
use crate::model::{IfaceRole, LinkState, PathTarget, as_v4, subnet_cidr};
use crate::{link, wifi};
use std::net::Ipv4Addr;

/// The gateway fields of one path. A path down (no carrier or no IPv4 address) has none.
#[derive(Debug, Default)]
pub(crate) struct GatewayRead {
    pub ip: Option<Ipv4Addr>,
    pub mac: Option<String>,
    /// The subnet in its one normal form: the network address and the prefix.
    pub subnet: Option<String>,
}

impl GatewayRead {
    /// Reads the gateway of `name` from its link state `l`. A configured gateway wins over the route.
    pub(crate) fn of(name: &str, l: &LinkState, cfg: &Config) -> Self {
        if !(l.carrier && l.ipv4.is_some()) {
            return Self::default();
        }
        let ip = cfg.targets.gateway.and_then(as_v4).or(l.gateway);
        Self {
            ip,
            mac: ip.and_then(|g| link::arp_mac(g, Some(name))),
            subnet: l.ipv4.zip(l.prefix_len).map(|(a, p)| subnet_cidr(a.into(), p)),
        }
    }

    /// The read of path `name` as a target, with the SSID read at the same moment.
    pub(crate) fn target(self, name: &str, role: IfaceRole, ssid: Option<String>) -> PathTarget {
        PathTarget { iface: name.into(), role, gateway_ip: self.ip.map(Into::into), gateway_mac: self.mac, subnet: self.subnet, ssid }
    }
}

/// The SSID of an associated Wi-Fi path; `None` for another path, a path not associated, or a read
/// that failed (`Unknown` for the SSID step, never a stale value).
pub(crate) fn ssid_of(name: &str, role: IfaceRole, nl: Option<&mut wifi::Nl80211>) -> Option<String> {
    match (role, nl) {
        (IfaceRole::Wifi, Some(nl)) => nl.station(name).ok().filter(|st| st.connected).and_then(|st| st.ssid),
        _ => None,
    }
}

/// The target of every path now: the gateway read, and the SSID of an associated Wi-Fi path.
pub fn read_targets(ifaces: &[(String, IfaceRole)], cfg: &Config) -> Vec<PathTarget> {
    let mut nl = wifi::Nl80211::open().ok();
    ifaces
        .iter()
        .map(|(name, role)| GatewayRead::of(name, &link::read(name), cfg).target(name, *role, ssid_of(name, *role, nl.as_mut())))
        .collect()
}
