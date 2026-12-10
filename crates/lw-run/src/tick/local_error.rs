//! IPv4 probes that failed on the host (ADR 0012 rule 7, task 0500). A probe whose socket could
//! not open, bind or send (`fd_limit`, `socket_failed`, ...: `probe::is_local_error`, the one rule
//! of both families) never left the host: it is not loss, and the sample does not record it.
//!
//! The sample of the tick is recorded without them. When no internet probe is left, no layer can
//! be named: `classify::instant_state` gives `unknown` (not measured), never an outage and never
//! `ok`. The link, Wi-Fi, traffic and IPv6 data of the tick stay.

use super::{Answers, ProbeResult};
use lw_sense::probe::failed_locally;

/// The answers `a` without the probes that failed on the host.
pub(super) fn drop_local(a: Answers) -> Answers {
    Answers {
        gw: a.gw.filter(|r| !failed_locally(r)),
        isp: a.isp.filter(|r| !failed_locally(r)),
        net: left_host(a.net),
        tcp: a.tcp.map(left_host).filter(|t| !t.is_empty()),
        dns: a.dns.filter(|(_, reply)| !failed_locally(&reply.result)),
    }
}

/// The probes of `rs` that left the host.
fn left_host(rs: Vec<ProbeResult>) -> Vec<ProbeResult> {
    rs.into_iter().filter(|r| !failed_locally(r)).collect()
}

#[cfg(test)]
#[path = "local_error_tests.rs"]
mod tests;
