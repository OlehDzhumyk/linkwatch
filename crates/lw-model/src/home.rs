//! The types of home mode (task 0570, docs/design/home-mode.md §6): the record of the home network
//! and the facts that one pass of the 5 s read gives. The rules are in `lw_core::home_network`. No
//! `Debug` text here holds an SSID, a MAC, an address or a fingerprint: a log line can print it.

use crate::IfaceRole;
use std::fmt;
use std::net::Ipv4Addr;

/// Most Wi-Fi names of one home. Reason: one router has a name for each band and one for a mesh.
pub const MAX_HOME_SSIDS: usize = 4;

/// Most declined networks. Reason: a laptop meets few networks that its owner is asked about; the list
/// must not grow without end.
pub const MAX_DECLINED: usize = 16;

/// The record of the home network, as `web-home.toml` holds it (`lw_config::home`).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct HomeRecord {
    pub enabled: bool,
    /// None only while home mode is off (a record that holds declined networks alone).
    pub gateway_mac: Option<String>,
    pub ssids: Vec<String>,
    /// The day of the confirmation on the host.
    pub confirmed: Option<String>,
    /// The fingerprint of the owner token that chose "full access for everyone". Absent, or the
    /// fingerprint of another token: off.
    pub everyone_for: Option<String>,
    /// SHA-256 of the SSID and the MAC of each network that the owner declined.
    pub declined: Vec<String>,
}

impl HomeRecord {
    /// Home mode on for this router and these networks. The choice "everyone" is off after it: it
    /// never comes back alone.
    #[must_use]
    pub fn turned_on(&self, gateway_mac: String, ssids: Vec<String>, confirmed: String) -> Self {
        let declined = self.declined.clone();
        Self { enabled: true, gateway_mac: Some(gateway_mac), ssids, confirmed: Some(confirmed), everyone_for: None, declined }
    }

    /// Home mode off, and the choice "everyone" with it.
    #[must_use]
    pub fn turned_off(&self) -> Self {
        Self { enabled: false, everyone_for: None, ..self.clone() }
    }

    /// With the choice "everyone" of the owner token with this fingerprint. It needs home mode on.
    #[must_use]
    pub fn with_everyone(&self, owner: String) -> Self {
        Self { everyone_for: self.enabled.then_some(owner), ..self.clone() }
    }

    /// Without the choice "everyone": "Revoke all" ends it (§6).
    #[must_use]
    pub fn without_everyone(&self) -> Self {
        Self { everyone_for: None, ..self.clone() }
    }

    /// With one more declined network; the oldest one goes when the list is full. A network that is in
    /// the list already changes nothing.
    #[must_use]
    pub fn with_declined(&self, hash: String) -> Self {
        let mut r = self.clone();
        if !r.declined.contains(&hash) {
            r.declined.push(hash);
            r.declined.drain(..r.declined.len().saturating_sub(MAX_DECLINED));
        }
        r
    }

    /// Whether the choice "everyone" is on for the owner token with the fingerprint `owner`. None:
    /// the service has no token, so there is no choice.
    #[must_use]
    pub fn everyone_on(&self, owner: Option<&str>) -> bool {
        self.enabled && owner.is_some() && self.everyone_for.as_deref() == owner
    }
}

impl fmt::Debug for HomeRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HomeRecord").field("enabled", &self.enabled).field("ssids", &self.ssids.len()).finish_non_exhaustive()
    }
}

/// Whether a Wi-Fi network needs a password that only its users know.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WifiPassword {
    /// Every key management of the access point is PSK or SAE.
    Yes,
    /// Open, WEP, OWE or 802.1X is possible.
    No,
    #[default]
    NotKnown,
}

/// One IPv4 address of the host.
#[derive(Clone, PartialEq, Eq)]
pub struct OwnAddr {
    pub iface: String,
    pub ip: Ipv4Addr,
    /// None: the kernel gave no netmask.
    pub prefix: Option<u8>,
}

impl fmt::Debug for OwnAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnAddr").field("iface", &self.iface).finish_non_exhaustive()
    }
}

/// The route from an own address of the host back to a peer, as the kernel answers at one moment
/// (rule E5, task 0576).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerRoute {
    pub iface: String,
    /// Through a gateway or a tunnel header, so the peer is not on the network of the interface.
    pub via_gateway: bool,
}

/// The network of one measured path, from one pass. None: not known.
#[derive(Clone, PartialEq, Eq)]
pub struct HomePath {
    pub iface: String,
    pub role: IfaceRole,
    pub ip: Option<Ipv4Addr>,
    pub prefix: Option<u8>,
    /// The gateway that the MAC belongs to: the configured one, else the one of the route.
    pub gateway_ip: Option<Ipv4Addr>,
    /// The gateway of the route. It differs from `gateway_ip` only with a configured gateway.
    pub route_gateway_ip: Option<Ipv4Addr>,
    pub gateway_mac: Option<String>,
    /// The neighbour entry of the gateway is a permanent one, so `gateway_mac` is None: such an entry is
    /// the same on each network and proves no router (task 0571).
    pub gateway_permanent: bool,
    pub ssid: Option<String>,
    /// The access point that the path is joined to.
    pub bssid: Option<String>,
    /// From the scan cache of the kernel in the same pass; read only while "everyone" is on.
    pub password: WifiPassword,
}

impl fmt::Debug for HomePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HomePath").field("iface", &self.iface).field("role", &self.role).finish_non_exhaustive()
    }
}

/// What the home rules need from the host. The 5 s read writes everything but `everyone_on` in one step.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HomeFacts {
    /// The start of the pass on the boot clock (it counts suspend), in ns. None: no pass yet.
    pub read_boot_ns: Option<u64>,
    pub paths: Vec<HomePath>,
    /// Every IPv4 address of every interface, virtual and tether too. None: not known.
    pub own_addrs: Option<Vec<OwnAddr>>,
    /// The choice "everyone" is on. The web layer writes it at its start and at each change.
    pub everyone_on: bool,
}

impl HomeFacts {
    /// Takes the facts of a new pass and keeps the flag of the web layer.
    pub fn set_pass(&mut self, read_boot_ns: Option<u64>, paths: Vec<HomePath>, own_addrs: Option<Vec<OwnAddr>>) {
        *self = Self { read_boot_ns, paths, own_addrs, everyone_on: self.everyone_on };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: &str = "02:00:00:00:00:01";
    const OWNER: &str = "0123456789abcdef";

    fn on_for_everyone() -> HomeRecord {
        let on = HomeRecord::default().turned_on(MAC.into(), vec!["TestNet".into()], "2026-12-22".into());
        HomeRecord { everyone_for: Some(OWNER.into()), declined: vec!["d".into()], ..on }
    }

    #[test]
    fn everyone_is_on_only_for_the_owner_token_that_chose_it() {
        let on = on_for_everyone();
        let absent = HomeRecord { everyone_for: None, ..on.clone() };
        let off = HomeRecord { enabled: false, ..on.clone() };
        let rows = [
            ("this owner token", &on, Some(OWNER), true),
            ("another owner token", &on, Some("fedcba9876543210"), false),
            ("no token", &on, None, false),
            ("absent", &absent, Some(OWNER), false),
            ("absent, no token", &absent, None, false),
            ("home mode off", &off, Some(OWNER), false),
            ("chosen", &absent.with_everyone(OWNER.into()), Some(OWNER), true),
        ];
        for (case, r, owner, want) in rows {
            assert_eq!(r.everyone_on(owner), want, "{case}");
        }
    }

    #[test]
    fn each_end_of_everyone_keeps_the_declined_networks() {
        let r = on_for_everyone();
        let mac = "02:00:00:00:00:02".to_string();
        let on = r.turned_on(mac.clone(), vec!["OtherNet".into()], "2026-12-23".into());
        for (case, got, enabled, ssid, mac) in [
            ("on", on, true, "OtherNet", mac.as_str()),
            ("revoke all", r.without_everyone(), true, "TestNet", MAC),
            ("off", r.turned_off(), false, "TestNet", MAC),
            ("chosen while home mode is off", r.turned_off().with_everyone(OWNER.into()), false, "TestNet", MAC),
        ] {
            assert_eq!(got.everyone_for, None, "{case}");
            assert_eq!((got.enabled, got.ssids[0].as_str(), got.gateway_mac.as_deref()), (enabled, ssid, Some(mac)), "{case}");
            assert_eq!(got.declined, r.declined, "{case}");
        }
    }

    #[test]
    fn a_full_list_of_declined_networks_loses_the_oldest() {
        let mut r = on_for_everyone();
        for n in 0..MAX_DECLINED {
            r = r.with_declined(format!("{n}"));
        }
        assert_eq!((r.declined.len(), r.declined[0].as_str()), (MAX_DECLINED, "0"), "the first one, `d`, is gone");
        let again = r.with_declined("0".into());
        assert!(again == r, "a network that is in the list already");
        assert!(again.enabled && again.everyone_for == r.everyone_for, "a decline changes nothing else");
    }

    #[test]
    fn no_debug_text_holds_a_private_value() {
        let path = HomePath {
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            ip: Some(Ipv4Addr::new(192, 0, 2, 11)),
            prefix: Some(24),
            gateway_ip: Some(Ipv4Addr::new(192, 0, 2, 1)),
            route_gateway_ip: Some(Ipv4Addr::new(192, 0, 2, 1)),
            gateway_mac: Some(MAC.into()),
            gateway_permanent: false,
            ssid: Some("TestNet".into()),
            bssid: Some("02:00:00:00:00:0b".into()),
            password: WifiPassword::Yes,
        };
        let own = OwnAddr { iface: "wlo1".into(), ip: Ipv4Addr::new(192, 0, 2, 11), prefix: Some(24) };
        let facts = HomeFacts { read_boot_ns: Some(1), paths: vec![path], own_addrs: Some(vec![own]), everyone_on: true };
        let text = format!("{facts:?} {:?}", on_for_everyone());
        assert!(text.contains("wlo1") && text.contains("HomeRecord"), "{text}");
        for private in ["TestNet", "02:00", "192.0.2", OWNER] {
            assert!(!text.contains(private), "{private} is in {text}");
        }
    }
}
