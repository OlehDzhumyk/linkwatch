//! The Path MTU probe of one target (task 0226, docs/design/path-trace.md §4): ICMP echoes with
//! "don't fragment" set (`IP_PMTUDISC_PROBE`) of total sizes 1500 down to 1280, three per size,
//! 100 ms apart. Collection only: the rows hold the raw results; no "black hole" decision.

use super::icmp::{self, EchoEnd, EchoSpec};
use crate::model::PmtuSize;
use std::future::Future;
use std::net::Ipv4Addr;
use std::time::Duration;

/// The limits of one probe (spec §4), each with its reason.
pub mod limits {
    use std::time::Duration;
    /// Ethernet, PPPoE (1492), then common tunnel and minimum IPv6 link sizes, largest first.
    pub const PMTU_SIZES: [u16; 6] = [1500, 1492, 1480, 1460, 1400, 1280];
    /// 3 echoes tell a lost size from one lost packet.
    pub const PMTU_TRIES: u8 = 3;
    /// The send gap of the trace: at most 10 packets per second.
    pub const PMTU_SEND_GAP: Duration = Duration::from_millis(100);
    /// The internet probe timeout of the default profile.
    pub const PMTU_TIMEOUT: Duration = Duration::from_millis(1000);
    /// 6 sizes x 3 echoes per target.
    pub const PMTU_MAX_PACKETS: u32 = 18;
}
use limits::*;

/// What one echo of a size got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PmtuEcho {
    Reply,
    /// An ICMP "fragmentation needed" with this next-hop MTU.
    FragNeeded(u16),
    /// The host refused the send (its interface MTU is smaller).
    LocalEmsgsize,
    Lost,
    /// A socket error with its code: the probe ends.
    Failed(&'static str),
}

/// The result of one probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PmtuOutcome {
    /// One row per size that was tried.
    pub sizes: Vec<PmtuSize>,
    /// The code of the socket error that ended the probe (review 0226 f5).
    pub error: Option<&'static str>,
}

/// What the probe needs from outside. Tests give a fake.
pub trait PmtuIo {
    fn echo(&mut self, size: u16) -> impl Future<Output = PmtuEcho> + Send;
    fn sleep(&mut self, d: Duration) -> impl Future<Output = ()> + Send;
    fn cancelled(&self) -> bool;
}

/// Sends the sizes of [`PMTU_SIZES`] in order and stops at the first size with all answers, at a
/// socket error (its code is kept) or at a cancel. One row per size that was tried.
pub async fn sizes<I: PmtuIo>(io: &mut I) -> PmtuOutcome {
    let mut rows = Vec::new();
    let mut error = None;
    let mut packets = 0u32;
    for size in PMTU_SIZES {
        let mut row = PmtuSize { size, sent: 0, answered: 0, local_emsgsize: false, frag_needed_mtu: None };
        let mut failed = false;
        for _ in 0..PMTU_TRIES {
            if io.cancelled() || packets >= PMTU_MAX_PACKETS {
                failed = true;
                break;
            }
            if packets > 0 {
                io.sleep(PMTU_SEND_GAP).await;
            }
            match io.echo(size).await {
                PmtuEcho::Reply => row.answered += 1,
                PmtuEcho::FragNeeded(mtu) => row.frag_needed_mtu = Some(mtu),
                PmtuEcho::Lost => {}
                // The host refuses this size each time: no packet left, no more tries.
                PmtuEcho::LocalEmsgsize => {
                    row.local_emsgsize = true;
                    break;
                }
                PmtuEcho::Failed(code) => {
                    (failed, error) = (true, Some(code));
                    break;
                }
            }
            packets += 1;
            row.sent += 1;
        }
        let done = row.answered == PMTU_TRIES;
        if row.sent > 0 || row.local_emsgsize {
            rows.push(row);
        }
        if done || failed {
            break;
        }
    }
    PmtuOutcome { sizes: rows, error }
}

/// The real [`PmtuIo`]: a new ping socket bound to the path per echo.
struct IcmpIo<'a> {
    iface: &'a str,
    target: Ipv4Addr,
    cancel: &'a (dyn Fn() -> bool + Send + Sync),
}

/// ICMP type 3 code 4: fragmentation needed and DF set.
const FRAG_NEEDED_CODE: u8 = 4;

impl PmtuIo for IcmpIo<'_> {
    async fn echo(&mut self, size: u16) -> PmtuEcho {
        let spec = EchoSpec { ttl: None, size: Some(size), probe_pmtu: true };
        match icmp::echo_detailed(self.iface, self.target, spec, PMTU_TIMEOUT).await {
            EchoEnd::Reply { .. } => PmtuEcho::Reply,
            EchoEnd::Icmp { icmp_type: icmp::ICMP_DEST_UNREACH, code: FRAG_NEEDED_CODE, info, .. } => {
                PmtuEcho::FragNeeded(u16::try_from(info).unwrap_or(u16::MAX))
            }
            EchoEnd::Icmp { .. } | EchoEnd::Timeout => PmtuEcho::Lost,
            EchoEnd::LocalEmsgsize => PmtuEcho::LocalEmsgsize,
            EchoEnd::Failed(code) => PmtuEcho::Failed(code),
        }
    }

    async fn sleep(&mut self, d: Duration) {
        tokio::time::sleep(d).await;
    }

    fn cancelled(&self) -> bool {
        (self.cancel)()
    }
}

/// Probes the path MTU of `iface` towards `target`. `cancel` is read before each send.
pub async fn probe(iface: &str, target: Ipv4Addr, cancel: &(dyn Fn() -> bool + Send + Sync)) -> PmtuOutcome {
    sizes(&mut IcmpIo { iface, target, cancel }).await
}

#[cfg(test)]
#[path = "pmtu_tests.rs"]
mod tests;
