//! How the network of a path is read. The start target, the 5 s gateway read and `check` use the
//! same fields, so the start rule and the watch compare like with like.

use crate::config::Config;
use crate::model::{IfaceRole, LinkState, PathTarget, WifiStation, as_v4, known_mac, subnet_cidr};
use crate::{link, wifi};
use std::net::Ipv4Addr;

/// The gateway fields of one path. A path down (no carrier or no IPv4 address) has none.
#[derive(Debug, Default)]
pub(crate) struct GatewayRead {
    pub ip: Option<Ipv4Addr>,
    pub mac: Option<String>,
    /// The gateway answered ARP with this group MAC (task 0700). It is no identity: only the security
    /// check reads it. None for a permanent entry: a person wrote it, no device answered.
    pub group_mac: Option<String>,
    /// The MAC is from a permanent entry: it does not say which router answers now (task 0570).
    pub mac_permanent: bool,
    /// The subnet in its one normal form: the network address and the prefix.
    pub subnet: Option<String>,
}

impl GatewayRead {
    /// Reads the gateway of `name` from its link state `l`. A configured gateway wins over the route.
    /// Nothing is known of a path without carrier or address, or with a link that nobody read (`None`).
    pub(crate) fn of(name: &str, l: Option<&LinkState>, cfg: &Config) -> Self {
        let Some(l) = l.filter(|l| l.carrier && l.ipv4.is_some()) else { return Self::default() };
        let ip = cfg.targets.gateway.and_then(as_v4).or(l.gateway);
        let entry = ip.and_then(|g| link::arp_entry(g, Some(name)));
        let subnet = l.ipv4.zip(l.prefix_len).map(|(a, p)| subnet_cidr(a.into(), p));
        Self { ip, subnet, ..Self::default() }.with_entry(entry)
    }

    /// The read with the neighbour entry of its gateway.
    pub(crate) fn with_entry(self, entry: Option<link::ArpEntry>) -> Self {
        let Some(link::ArpEntry { mac, group_mac, permanent, .. }) = entry else { return self };
        Self { mac_permanent: permanent && mac.is_some(), group_mac: group_mac.filter(|_| !permanent), mac, ..self }
    }

    /// The read of path `name` as a target, with the SSID read at the same moment. A MAC that names no
    /// router is not in it, so `meta.json` never gets one.
    pub(crate) fn target(self, name: &str, role: IfaceRole, ssid: Option<String>) -> PathTarget {
        let gateway_mac = known_mac(self.mac);
        PathTarget { iface: name.into(), role, gateway_ip: self.ip.map(Into::into), gateway_mac, subnet: self.subnet, ssid }
    }
}

/// The station state of an associated Wi-Fi path: the SSID and the access point of one read. `None`
/// for another path, a path not associated, or a read that failed (`Unknown` for the SSID step, never
/// a stale value).
pub(crate) fn station_of(name: &str, role: IfaceRole, nl: Option<&mut wifi::Nl80211>) -> Option<WifiStation> {
    match (role, nl) {
        (IfaceRole::Wifi, Some(nl)) => nl.station(name).ok().filter(|st| st.connected),
        _ => None,
    }
}

/// The target of every path now: the gateway read, and the SSID of an associated Wi-Fi path.
pub fn read_targets(ifaces: &[(String, IfaceRole)], cfg: &Config) -> Vec<PathTarget> {
    let mut nl = wifi::Nl80211::open().ok();
    ifaces
        .iter()
        .map(|(name, role)| {
            let ssid = station_of(name, *role, nl.as_mut()).and_then(|st| st.ssid);
            GatewayRead::of(name, link::read(name).as_ref(), cfg).target(name, *role, ssid)
        })
        .collect()
}
