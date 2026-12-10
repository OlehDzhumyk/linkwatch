//! The class of a trace responder, decided at record time (task 0226, docs/design/path-trace.md
//! §5.3). The first class that applies wins; only `isp_hop` and `public` keep the address.

use crate::model::{HopClass, Ipv4Scope};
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
    } else {
        match Ipv4Scope::of(addr) {
            Ipv4Scope::Shared => HopClass::Cgnat,
            Ipv4Scope::Global => HopClass::Public,
            _ => HopClass::Private,
        }
    }
}

#[cfg(test)]
#[path = "trace_class_tests.rs"]
mod tests;
