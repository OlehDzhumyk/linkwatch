//! The facts of home mode (task 0570, docs/design/home-mode.md §6 "Observation"). One pass of
//! `security_loop` collects them and writes them to `Live` in one step, so a rule never reads the
//! router of one pass with the Wi-Fi of another. No fact is logged.

use super::*;
use crate::model::{HomePath, ScanBss, WifiPassword, WifiStation, known_mac, mac_octets};

/// The MAC that says which router answers now. A permanent neighbour entry is the same on each network:
/// it proves no router. Nor does a MAC that names no device ([`known_mac`]).
fn router_mac(gateway: &GatewayRead) -> Option<String> {
    known_mac(gateway.mac.clone()).filter(|_| !gateway.mac_permanent)
}

/// Whether the Wi-Fi of access point `joined` has a password, from the scan cache of the kernel (rule E3).
/// The kernel keeps the entry of the joined access point and marks it as associated. Only this one entry
/// counts: none, one of another access point (the path moved between two reads), or more than one (a
/// Wi-Fi 7 connection with several links) is "not known".
fn password_of(joined: &str, cache: &[ScanBss]) -> WifiPassword {
    let mut marked = cache.iter().filter(|b| b.associated);
    let (Some(entry), None, Some(joined)) = (marked.next(), marked.next(), mac_octets(joined)) else {
        return WifiPassword::NotKnown;
    };
    if mac_octets(&entry.bssid) == Some(joined) { entry.password } else { WifiPassword::NotKnown }
}

pub(super) struct HomePass {
    /// The start of the pass: a slow pass makes its facts older, never newer.
    read_boot_ns: u64,
    /// "Full access for everyone" is on: only then the pass reads the scan cache.
    everyone_on: bool,
    paths: Vec<HomePath>,
}

impl HomePass {
    pub(super) fn start(live: &Live) -> Self {
        Self { read_boot_ns: clock::boot_ns(), everyone_on: live.read(|s| s.home.everyone_on), paths: Vec::new() }
    }

    /// The network of path `name` from the reads of this pass. `nl` reads the scan cache, after the
    /// station and in the same pass. It starts no scan. A link that nobody read (`l` is `None`) names no
    /// address: no home is proved with it.
    pub(super) fn add(
        &mut self,
        (name, role): (&str, IfaceRole),
        l: Option<&LinkState>,
        gateway: &GatewayRead,
        station: Option<&WifiStation>,
        nl: Option<&mut wifi::Nl80211>,
    ) {
        let cache = || {
            let read = nl.and_then(|nl| nl.scan_results(name).ok()).unwrap_or_default();
            #[cfg(test)]
            let read = fs_b11_security_loop::scan_cache_of(name, read);
            read
        };
        let joined = station.and_then(|s| s.bssid.as_deref()).filter(|_| self.everyone_on);
        let password = joined.map_or(WifiPassword::NotKnown, |ap| password_of(ap, &cache()));
        let l = l.filter(|l| l.carrier && l.ipv4.is_some());
        self.paths.push(HomePath {
            iface: name.into(),
            role,
            ip: l.and_then(|l| l.ipv4),
            prefix: l.and_then(|l| l.prefix_len),
            gateway_ip: gateway.ip,
            route_gateway_ip: l.and_then(|l| l.gateway),
            gateway_mac: router_mac(gateway),
            gateway_permanent: gateway.mac_permanent,
            ssid: station.and_then(|s| s.ssid.clone()),
            bssid: station.and_then(|s| s.bssid.clone()),
            password,
        });
    }

    /// Writes the pass. The clock gives 0 when it cannot answer: no read time then.
    pub(super) fn write(self, live: &Live) {
        let own_addrs = lw_sense::own_addrs::read();
        let read_boot_ns = (self.read_boot_ns > 0).then_some(self.read_boot_ns);
        live.update(|s| s.home.set_pass(read_boot_ns, self.paths, own_addrs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_entry_of_the_kernel_names_the_router() {
        const MAC: &str = "00:00:5e:00:53:01";
        // (case, the MAC of the entry, permanent, the router)
        let rows = [
            ("an entry that the kernel learned", Some(MAC), false, Some(MAC)),
            ("a permanent entry", Some(MAC), true, None),
            ("no entry", None, false, None),
            ("the placeholder of macOS", Some("02:00:00:00:00:00"), false, None),
            ("a real local MAC", Some("02:11:22:33:44:55"), false, Some("02:11:22:33:44:55")),
        ];
        for (case, mac, mac_permanent, want) in rows {
            let read = GatewayRead { mac: mac.map(Into::into), mac_permanent, ..GatewayRead::default() };
            assert!(router_mac(&read).as_deref() == want, "{case}");
        }
    }

    /// A configured gateway is known without a link read, but it proves no home then.
    #[test]
    fn a_link_that_nobody_read_names_no_router_and_no_address() {
        let (own, router) = (Ipv4Addr::new(192, 0, 2, 5), Ipv4Addr::new(192, 0, 2, 1));
        let mut cfg = Config::default();
        cfg.targets.gateway = Some(router.into());
        let read = LinkState { present: true, up: true, carrier: true, ipv4: Some(own), prefix_len: Some(24), ..LinkState::default() };
        // (case, the link, the address and the gateway of the path)
        for (case, link, want) in [("read", Some(&read), (Some(own), Some(router))), ("nobody read it", None, (None, None))] {
            let gateway = GatewayRead::of("lw-none0", link, &cfg);
            let mut pass = HomePass { read_boot_ns: 1, everyone_on: false, paths: Vec::new() };
            pass.add(("lw-none0", IfaceRole::Ethernet), link, &gateway, None, None);
            let path = &pass.paths[0];
            assert_eq!((path.ip, path.gateway_ip), want, "{case}");
            assert!(path.gateway_mac.is_none() && path.route_gateway_ip.is_none(), "{case}");
            assert_eq!(gateway.subnet.is_some(), link.is_some(), "{case}: the subnet");
        }
    }

    #[test]
    fn only_the_entry_of_the_joined_access_point_says_if_there_is_a_password() {
        use WifiPassword::{No, NotKnown, Yes};
        const AP: &str = "00:00:5e:00:53:a0";
        const OTHER_AP: &str = "00:00:5e:00:53:a1";
        let entry = |bssid: &str, associated, password| ScanBss { bssid: bssid.into(), associated, password, ..ScanBss::default() };
        let rows = [
            ("the joined one", vec![entry(OTHER_AP, false, No), entry(AP, true, Yes)], Yes),
            ("the joined one without a password", vec![entry(OTHER_AP, false, Yes), entry(AP, true, No)], No),
            ("the case of the address", vec![entry(&AP.to_uppercase(), true, Yes)], Yes),
            ("its keys are not known", vec![entry(AP, true, NotKnown)], NotKnown),
            ("an empty cache, or a failed read", vec![], NotKnown),
            ("not marked as associated", vec![entry(AP, false, Yes)], NotKnown),
            ("another access point is marked", vec![entry(OTHER_AP, true, Yes), entry(AP, false, Yes)], NotKnown),
            ("two are marked", vec![entry(AP, true, Yes), entry(OTHER_AP, true, Yes)], NotKnown),
            ("the same one is marked twice", vec![entry(AP, true, Yes), entry(AP, true, No)], NotKnown),
        ];
        for (case, cache, want) in rows {
            assert_eq!(password_of(AP, &cache), want, "{case}");
        }
        assert_eq!(password_of("no address", &[entry("no address", true, Yes)]), NotKnown, "no readable address");
    }
}
