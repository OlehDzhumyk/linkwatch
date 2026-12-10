//! The class of a trace responder, decided at record time (task 0226, docs/design/path-trace.md
//! §5.3). The first class that applies wins; only `isp_hop` and `public` keep the address.

use crate::model::HopClass;
use std::net::Ipv4Addr;

/// What the path knows when the trace runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HopCtx {
    /// The gateway of the path.
    pub gateway: Option<Ipv4Addr>,
    /// The own address and prefix length of the path.
    pub subnet: Option<(Ipv4Addr, u8)>,
    /// The known ISP hop of the run (`discover_isp_hop`).
    pub isp_hop: Option<Ipv4Addr>,
}

/// The class of the responder `addr` (spec §5.3 table, in its order).
pub fn hop_class(addr: Ipv4Addr, ctx: &HopCtx) -> HopClass {
    if ctx.gateway == Some(addr) {
        HopClass::Gateway
    } else if ctx.subnet.is_some_and(|(own, len)| crate::link::in_subnet(addr, own, len)) {
        HopClass::Lan
    } else if ctx.isp_hop == Some(addr) {
        HopClass::IspHop
    } else if is_cgnat(addr) {
        HopClass::Cgnat
    } else if !is_global(addr) {
        HopClass::Private
    } else {
        HopClass::Public
    }
}

/// 100.64.0.0/10, the shared address space of RFC 6598.
fn is_cgnat(a: Ipv4Addr) -> bool {
    let o = a.octets();
    o[0] == 100 && (o[1] & 0xc0) == 64
}

/// A globally routable address: not RFC 1918, link-local, loopback, unspecified, broadcast,
/// multicast, documentation, benchmarking (198.18.0.0/15), IETF protocol (192.0.0.0/24),
/// "this network" (0.0.0.0/8) or reserved (240.0.0.0/4). CGNAT is decided before this.
fn is_global(a: Ipv4Addr) -> bool {
    let o = a.octets();
    let this_net = o[0] == 0;
    let ietf = o[0] == 192 && o[1] == 0 && o[2] == 0;
    let bench = o[0] == 198 && (o[1] & 0xfe) == 18;
    let reserved = o[0] >= 240;
    !(a.is_private()
        || a.is_link_local()
        || a.is_loopback()
        || a.is_broadcast()
        || a.is_multicast()
        || a.is_documentation()
        || this_net
        || ietf
        || bench
        || reserved)
}

#[cfg(test)]
#[path = "trace_class_tests.rs"]
mod tests;
