//! IPv4 probes that failed on the host (ADR 0012 rule 7, task 0500). A probe whose socket could
//! not open, bind or send (`fd_limit`, `socket_failed`, ...: `probe::is_local_error`, the one rule
//! of both families) never left the host: it is not loss, and the sample does not record it.
//!
//! The state of a failing tick names a layer by which probes answered (`classify::instant_state`).
//! When no internet probe answered and a local error hid the internet layer or the gateway, no
//! layer can be named: the tick is not measured for the path. It is not recorded, so the live
//! verdict and the analyzer see "no data" for it (not-measured time), never an outage and never
//! `ok`.

use super::{Answers, ProbeResult};
use lw_sense::probe::failed_locally;

/// The answers of one path in a tick that the sample may record, and whether the tick can be
/// classified at all.
pub(super) struct Kept {
    pub(super) answers: Answers,
    pub(super) measured: bool,
}

/// The answers `a` without the probes that failed on the host, and whether the tick is measured.
pub(super) fn drop_local(a: Answers) -> Kept {
    let gw_hidden = a.gw.as_ref().is_some_and(failed_locally);
    let sent = a.net.len() + a.tcp.as_ref().map_or(0, Vec::len);
    let net = left_host(a.net);
    let tcp = a.tcp.map(left_host).filter(|t| !t.is_empty());
    let kept = net.len() + tcp.as_ref().map_or(0, Vec::len);
    let internet_hidden = kept == 0 && kept < sent;
    let answered = net.iter().chain(tcp.iter().flatten()).any(|r| r.ok);
    let measured = answered || !(gw_hidden || internet_hidden);
    let answers = Answers {
        gw: a.gw.filter(|r| !failed_locally(r)),
        isp: a.isp.filter(|r| !failed_locally(r)),
        net,
        tcp,
        dns: a.dns.filter(|(_, reply)| !failed_locally(&reply.result)),
    };
    Kept { answers, measured }
}

/// The probes of `rs` that left the host.
fn left_host(rs: Vec<ProbeResult>) -> Vec<ProbeResult> {
    rs.into_iter().filter(|r| !failed_locally(r)).collect()
}

#[cfg(test)]
#[path = "local_error_tests.rs"]
mod tests;
