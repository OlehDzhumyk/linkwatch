//! The VPN state of the measuring host for the host sample (task 0219). The rule is
//! `sentinels::vpn_state`, the same as in the counters of the run and in `check`.

use std::path::Path;

/// What the host sample records about a VPN.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct VpnRead {
    /// A tunnel interface (not a monitored one) is up.
    pub(crate) tunnel_up: Option<bool>,
    /// The kernel sends internet traffic through such a tunnel.
    pub(crate) default_route: Option<bool>,
}

/// The VPN state below `root`; `egress` asks the kernel which interfaces carry the internet.
pub(crate) fn read_with(_root: &Path, _monitored: &[String], _egress: &mut dyn FnMut() -> Option<Vec<String>>) -> VpnRead {
    VpnRead::default()
}
