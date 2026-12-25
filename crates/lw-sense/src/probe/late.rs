//! What an echo of the tick has more than another echo (task 0668): the hops that it can name in a refusal.

use std::net::IpAddr;

/// The addresses that a path knows, to give the sender of a refusal its role. They are never stored with it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hops {
    pub gateway: Option<IpAddr>,
    pub isp_hop: Option<IpAddr>,
}

/// Which echo of the tick a probe is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EchoAt {
    pub hops: Hops,
}
