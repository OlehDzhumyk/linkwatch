//! The IPv4 echo socket of the tick loop. [`Kernel`] sends real ICMP; a test gives a fake, so a
//! test on a host without ping permission (the CI container) still sees the answers it wants
//! (task 0500). IPv6 has its own seam: [`lw_sense::probe::v6::Net6`].

use crate::model::ProbeResult;
use lw_sense::probe::v6::Kernel;
use std::future::Future;
use std::net::IpAddr;
use std::time::Duration;

/// The IPv4 echo of one probe.
pub(super) trait Echo4: Sync {
    /// One ICMP echo to `dst` through `iface`.
    fn echo4(&self, iface: &str, dst: IpAddr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send;
}

impl Echo4 for Kernel {
    fn echo4(&self, iface: &str, dst: IpAddr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        lw_sense::probe::icmp::ping(iface, dst, timeout)
    }
}
