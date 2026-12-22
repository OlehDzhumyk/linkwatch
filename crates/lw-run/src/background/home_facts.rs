//! The facts of home mode (task 0570, docs/design/home-mode.md §6 "Observation"). One pass of
//! `security_loop` collects them and writes them to `Live` in one step, so a rule never reads the
//! router of one pass with the Wi-Fi of another. No fact is logged.

use super::*;
use crate::model::{HomePath, WifiPassword, WifiStation};

/// The MAC that says which router answers now. A permanent neighbour entry is the same on each network:
/// it proves no router.
fn router_mac(gateway: &GatewayRead) -> Option<String> {
    gateway.mac.clone().filter(|_| !gateway.mac_permanent)
}

pub(super) struct HomePass {
    /// The start of the pass: a slow pass makes its facts older, never newer.
    read_boot_ns: u64,
    paths: Vec<HomePath>,
}

impl HomePass {
    pub(super) fn start() -> Self {
        Self { read_boot_ns: clock::boot_ns(), paths: Vec::new() }
    }

    /// The network of path `name` from the reads of this pass. The password answer is not known until
    /// task 0576 reads the scan cache.
    pub(super) fn add(&mut self, name: &str, role: IfaceRole, l: &LinkState, gateway: &GatewayRead, station: Option<&WifiStation>) {
        let ip = l.ipv4.filter(|_| l.carrier);
        self.paths.push(HomePath {
            iface: name.into(),
            role,
            ip,
            prefix: ip.and(l.prefix_len),
            gateway_ip: gateway.ip,
            route_gateway_ip: ip.and(l.gateway),
            gateway_mac: router_mac(gateway),
            gateway_permanent: gateway.mac_permanent,
            ssid: station.and_then(|s| s.ssid.clone()),
            bssid: station.and_then(|s| s.bssid.clone()),
            password: WifiPassword::NotKnown,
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
        ];
        for (case, mac, mac_permanent, want) in rows {
            let read = GatewayRead { mac: mac.map(Into::into), mac_permanent, ..GatewayRead::default() };
            assert!(router_mac(&read).as_deref() == want, "{case}");
        }
    }
}
