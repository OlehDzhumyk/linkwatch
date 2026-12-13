//! The VPN state of the measuring host for the host sample (task 0219). The rule is
//! `sentinels::vpn_state`, the same as in the counters of the run and in `check`.

use crate::sentinels::{egress, vpn_state};
use std::path::Path;

/// What the host sample records about a VPN.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct VpnRead {
    /// A tunnel interface (not a monitored one) is up. None: unknown.
    pub(crate) tunnel_up: Option<bool>,
    /// The kernel sends internet traffic through such a tunnel. None: unknown.
    pub(crate) default_route: Option<bool>,
}

/// The VPN state below `root`; `ask` asks the kernel which interfaces carry the internet.
pub(crate) fn read_with(root: &Path, monitored: &[String], ask: &mut dyn FnMut() -> Option<Vec<String>>) -> VpnRead {
    match vpn_state(&root.join("sys/class/net"), monitored, ask) {
        Some(s) => VpnRead { tunnel_up: Some(s.tunnel_up), default_route: s.default_route },
        None => VpnRead::default(),
    }
}

/// The VPN state of this host. `monitored` are the paths of the run: a monitored `wg0` is not a VPN.
pub(crate) fn read(monitored: &[String]) -> VpnRead {
    read_with(Path::new("/"), monitored, &mut egress)
}
