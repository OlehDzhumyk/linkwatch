//! A probe socket factory for tests of the tick loop on a host without ping permission (the CI
//! container): every probe is sent and gets no answer, so it is loss and not a local error.

use super::Echo4;
use crate::model::ProbeResult;
use lw_sense::probe::dns6::Dns6Reply;
use lw_sense::probe::v6::Net6;
use std::future::Future;
use std::net::{IpAddr, Ipv6Addr, SocketAddrV6};
use std::time::Duration;

/// Sends every probe and gets no answer from any of them.
pub(super) struct SilentNet;

fn lost() -> std::future::Ready<ProbeResult> {
    std::future::ready(ProbeResult::fail("timeout"))
}

impl Echo4 for SilentNet {
    fn echo4(&self, _: &str, _: IpAddr, _: Duration) -> impl Future<Output = ProbeResult> + Send {
        lost()
    }
}

impl Net6 for SilentNet {
    fn echo(&self, _: &str, _: Ipv6Addr, _: Duration) -> impl Future<Output = ProbeResult> + Send {
        lost()
    }
    fn connect(&self, _: &str, _: SocketAddrV6, _: Duration) -> impl Future<Output = ProbeResult> + Send {
        lost()
    }
    fn aaaa(&self, _: &str, _: Ipv6Addr, _: &str, _: Duration) -> impl Future<Output = Dns6Reply> + Send {
        std::future::ready(Dns6Reply { answer: None, result: ProbeResult::fail("timeout") })
    }
}
