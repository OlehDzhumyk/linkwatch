//! The IPv6 probes of one path in one tick (task 0228 part A, ADR 0012): ICMPv6 echo to the IPv6
//! gateway and the IPv6 internet targets, TCP connect over IPv6, one AAAA query over IPv6.
//!
//! Collect only (owner decision D2): this module measures; it makes no state, verdict or finding.
//! The tick wiring and the `Sample` fields are task 0462.
//!
//! Rules that hold here:
//! * `ipv6 = "off"`, no usable global IPv6 address, or nothing to probe: no IPv6 packet is sent.
//! * Every probe has its own timeout, and the whole round has a hard limit ([`round_limit`]), so
//!   an IPv6 round never holds the IPv4 probes of the tick that run beside it.
//! * A local send error (the socket cannot open, bind or send) is not loss (ADR 0012 rule 7):
//!   [`is_local_error`], [`Round6::all_local`], [`Round6::lost`].

use super::dns6::Dns6Reply;
use crate::model::ProbeResult;
use std::future::Future;
use std::net::{Ipv6Addr, SocketAddrV6};
use std::time::Duration;

/// `[targets] ipv6`: probe IPv6 when the path has it (`Auto`), or never (`Off`).
pub use crate::model::Ipv6Mode;

/// Time over the probe timeout that a whole round may take before it is dropped: socket set-up
/// and task wake-up. A round over the limit is "not measured" (absent), never loss.
const ROUND_SLACK: Duration = Duration::from_millis(50);

/// The hard time limit of a round whose probes have the timeout `timeout`.
pub fn round_limit(timeout: Duration) -> Duration {
    timeout + ROUND_SLACK
}

/// The probe sockets. [`Kernel`] opens real sockets; a test gives a fake that counts sends.
pub trait Net6: Sync {
    /// One ICMPv6 echo to `dst` through `iface`.
    fn echo(&self, iface: &str, dst: Ipv6Addr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send;
    /// One TCP connect to `dst` through `iface`.
    fn connect(&self, iface: &str, dst: SocketAddrV6, timeout: Duration) -> impl Future<Output = ProbeResult> + Send;
    /// One AAAA query for `name` to `server` through `iface`.
    fn aaaa(&self, iface: &str, server: Ipv6Addr, name: &str, timeout: Duration) -> impl Future<Output = Dns6Reply> + Send;
}

/// Real sockets bound to the interface.
pub struct Kernel;

impl Net6 for Kernel {
    fn echo(&self, iface: &str, dst: Ipv6Addr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        super::icmp6::ping(iface, dst, timeout)
    }
    fn connect(&self, iface: &str, dst: SocketAddrV6, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        super::tcp6::connect(iface, dst, timeout)
    }
    fn aaaa(&self, iface: &str, server: Ipv6Addr, name: &str, timeout: Duration) -> impl Future<Output = Dns6Reply> + Send {
        super::dns6::query(iface, server, name, timeout)
    }
}

/// What the IPv6 round of one path probes in one tick.
#[derive(Debug, Clone, Default)]
pub struct Plan6<'a> {
    /// The path has a usable global IPv6 address (not tentative, not `dadfailed`, not
    /// deprecated). False: "no IPv6 here", no probe is sent.
    pub has_global: bool,
    /// Next hop of the IPv6 default route of the path, usually link-local.
    pub gateway6: Option<Ipv6Addr>,
    /// IPv6 internet targets: literal addresses from config, never names (ADR 0012 hard case 3).
    pub internet6: &'a [Ipv6Addr],
    /// TCP connect targets over IPv6; empty: no TCP in this tick.
    pub tcp6: &'a [SocketAddrV6],
    /// The resolver of the AAAA query; `None`: no DNS in this tick.
    pub dns6: Option<Ipv6Addr>,
    pub dns_name: &'a str,
    pub timeout: Duration,
}

/// The IPv6 answers of one path in one tick.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Round6 {
    pub gw6: Option<ProbeResult>,
    pub net6: Vec<ProbeResult>,
    pub tcp6: Vec<ProbeResult>,
    pub dns6: Option<Dns6Reply>,
}

impl Round6 {
    fn results(&self) -> impl Iterator<Item = &ProbeResult> {
        self.gw6.iter().chain(&self.net6).chain(&self.tcp6).chain(self.dns6.as_ref().map(|d| &d.result))
    }

    /// Every probe failed locally (ADR 0012 rule 7): the tick is "not measured" for IPv6.
    pub fn all_local(&self) -> bool {
        let mut any = false;
        for r in self.results() {
            any = true;
            if !r.err.as_deref().is_some_and(is_local_error) {
                return false;
            }
        }
        any
    }

    /// Probes that left the host and got no answer: the only ones that count as loss.
    pub fn lost(&self) -> usize {
        self.results().filter(|r| counts_as_loss(r)).count()
    }
}

/// True for an error code of a probe that never left the host (ADR 0012 rule 7): the socket could
/// not open, bind, connect locally (a UDP or ICMPv6 `connect`, or a TCP `connect(2)` that fails at
/// once, before EINPROGRESS: [`super::tcp6`]) or send, the host has no usable source address (for example a
/// privacy address that just expired), the host has no free file descriptor, or the ping socket is
/// not allowed.
pub fn is_local_error(code: &str) -> bool {
    matches!(
        code,
        "socket_failed"
            | "bind_failed"
            | "connect_failed"
            | "send_failed"
            | "permission"
            | "no_device"
            | "no_addr"
            | "net_down"
            | "bad_name"
            | super::FD_LIMIT
            | super::IPV6_UNSUPPORTED
    )
}

/// Where in a probe a socket error came (review 0228 r1 f1, f2): the same errno can be local at
/// one stage and a network answer at another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// `socket`, `bind_device`, a UDP or ICMPv6 `connect` (it sends nothing), or a TCP
    /// `connect(2)` that fails at once (no SYN left the host; review 0228 r2 f1).
    Open,
    /// The first `send`.
    Send,
    /// A `recv` after the request left the host (ICMPv6 echo, DNS over UDP).
    Recv,
    /// A TCP connect error after EINPROGRESS: the SYN left the host.
    TcpConnect,
}

/// The error code of the socket error `e` at `stage`. After the request left the host, EACCES
/// and EPERM are a rejection from the network (ICMPv6 Destination Unreachable codes 1, 5, 6, or
/// a TCP reject), not the local permission; an unknown TCP connect error (reset, abort, protocol)
/// came after the SYN. Both count as loss.
pub(crate) fn code_at(stage: Stage, e: &std::io::Error) -> &'static str {
    use super::err_code;
    let rejected = matches!(e.raw_os_error(), Some(libc::EACCES | libc::EPERM));
    match stage {
        Stage::Open => err_code(e, "socket_failed"),
        Stage::Send => err_code(e, "send_failed"),
        Stage::Recv if rejected => "prohibited",
        Stage::Recv => err_code(e, "recv_failed"),
        Stage::TcpConnect if rejected => "prohibited",
        Stage::TcpConnect => err_code(e, "tcp_failed"),
    }
}

/// True when `r` is a probe that left the host and got no reply, or an ICMPv6 error from the network.
pub fn counts_as_loss(r: &ProbeResult) -> bool {
    !r.ok && !r.err.as_deref().is_some_and(is_local_error)
}

/// Whether a round sends anything: `ipv6 = "auto"`, a usable global address and a target.
pub fn will_probe(mode: Ipv6Mode, plan: &Plan6<'_>) -> bool {
    let any_target = plan.gateway6.is_some() || !plan.internet6.is_empty() || !plan.tcp6.is_empty() || plan.dns6.is_some();
    mode == Ipv6Mode::Auto && plan.has_global && any_target
}

/// Probes IPv6 on `iface` by `plan`. `None`: not measured in this tick (`ipv6 = "off"`, no usable
/// global address, nothing to probe, or the round went over [`round_limit`]); nothing was sent in
/// the first three cases.
pub async fn round<N: Net6>(net: &N, mode: Ipv6Mode, iface: &str, plan: &Plan6<'_>) -> Option<Round6> {
    if !will_probe(mode, plan) {
        return None;
    }
    let t = plan.timeout;
    let gw = async {
        match plan.gateway6 {
            Some(g) => Some(net.echo(iface, g, t).await),
            None => None,
        }
    };
    let internet = join_all(plan.internet6.iter().map(|ip| net.echo(iface, *ip, t)));
    let tcp = join_all(plan.tcp6.iter().map(|a| net.connect(iface, *a, t)));
    let dns = async {
        match plan.dns6 {
            Some(s) => Some(net.aaaa(iface, s, plan.dns_name, t).await),
            None => None,
        }
    };
    let all = async {
        let (gw6, net6, tcp6, dns6) = tokio::join!(gw, internet, tcp, dns);
        Round6 { gw6, net6, tcp6, dns6 }
    };
    tokio::time::timeout(round_limit(t), all).await.ok()
}

/// Runs `futs` concurrently and keeps their order (this crate does not depend on `futures`).
async fn join_all<F: Future>(futs: impl Iterator<Item = F>) -> Vec<F::Output> {
    use std::task::Poll;
    let mut pending: Vec<_> = futs.map(|f| Some(Box::pin(f))).collect();
    let mut done: Vec<Option<F::Output>> = pending.iter().map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut all = true;
        for (slot, res) in pending.iter_mut().zip(done.iter_mut()) {
            let Some(f) = slot else { continue };
            match f.as_mut().poll(cx) {
                Poll::Ready(v) => {
                    *res = Some(v);
                    *slot = None;
                }
                Poll::Pending => all = false,
            }
        }
        if all { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;
    done.into_iter().flatten().collect()
}

#[cfg(test)]
#[path = "v6_tests.rs"]
mod tests;
