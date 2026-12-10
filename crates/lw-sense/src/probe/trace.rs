//! A low-rate per-hop ICMP trace of one path towards its first internet target (task 0226,
//! docs/design/path-trace.md §3). TTL 1 to 12, 3 echoes per TTL, one echo in flight, the next one
//! 100 ms after the last send, each echo waits at most 300 ms; at most 36 packets and 5000 ms. The unprivileged ping socket of
//! [`super::icmp`]; no new capability, no subprocess. Each responder gets its class at record time
//! ([`hop_class`]): only `isp_hop` and `public` keep the address.

use super::icmp::{self, EchoEnd, EchoSpec};
use super::trace_class::{HopCtx, hop_class};
use crate::model::{HopAnswer, TraceHop, TraceStop};
use std::future::Future;
use std::net::Ipv4Addr;
use std::time::Duration;

/// The limits of one trace (spec §3), each with its reason.
pub mod limits {
    use std::time::Duration;
    /// A home route reaches a large network in at most 10 to 12 hops.
    pub const TRACE_MAX_HOPS: u8 = 12;
    /// 3 answers give loss in steps of 33 %, as `traceroute`.
    pub const TRACE_PROBES_PER_HOP: u8 = 3;
    /// At most 10 packets per second, below common ICMP rate limits (1 to 100 per s).
    pub const TRACE_SEND_GAP: Duration = Duration::from_millis(100);
    /// The wait for one echo of a trace (review 0226 f2, task 0483). A router on a home route answers
    /// in well under 300 ms; a later answer counts as lost for that hop. 4 silent hops (12 x 300 ms
    /// = 3.6 s) after up to 4 hops that answer then end `silent` inside the 5000 ms limit, and one
    /// router that does not answer ICMP costs 0.9 s, not 3 s, so the walk goes on beyond it.
    pub const TRACE_PROBE_TIMEOUT: Duration = Duration::from_millis(300);
    /// After 4 hops in a row with no answer, more hops add no fact.
    pub const TRACE_SILENT_STOP: u8 = 4;
    /// 12 x 3; a hard stop also when a bug makes more.
    pub const TRACE_MAX_PACKETS: u32 = 36;
    /// 36 x 100 ms plus the last timeout (3.9 s), rounded up; it also bounds slow answers.
    pub const TRACE_MAX_DURATION: Duration = Duration::from_millis(5000);
}
use limits::*;

/// One answer to a TTL-limited echo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TtlAnswer {
    pub from: Ipv4Addr,
    pub kind: HopAnswer,
    pub rtt: Duration,
}

/// What a trace needs from outside: the socket and the clock. Tests give a fake.
pub trait TraceIo {
    /// Sends one echo with IP TTL `ttl` and waits up to `timeout`. `Ok(None)`: no answer;
    /// `Err`: a socket error code.
    fn probe(&mut self, ttl: u8, timeout: Duration) -> impl Future<Output = Result<Option<TtlAnswer>, &'static str>> + Send;
    fn sleep(&mut self, d: Duration) -> impl Future<Output = ()> + Send;
    /// The time since the trace started (monotonic).
    fn elapsed(&self) -> Duration;
    /// The run stops or `deep` ended.
    fn cancelled(&self) -> bool;
}

/// The result of one trace.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceOutcome {
    pub stop: TraceStop,
    pub duration_ms: u64,
    /// One row per TTL that was sent, in TTL order.
    pub hops: Vec<TraceHop>,
    /// Echoes sent.
    pub packets: u32,
    /// The code of the socket error of stop `error` (review 0226 f5).
    pub error: Option<&'static str>,
}

/// The answers of one TTL so far.
struct Row {
    ttl: u8,
    sent: u8,
    answers: Vec<TtlAnswer>,
}

impl Row {
    fn hop(&self, ctx: &HopCtx) -> TraceHop {
        let first = self.answers.first();
        let class = first.map_or(crate::model::HopClass::None, |a| hop_class(a.from, ctx));
        let mut rtts: Vec<f64> = self.answers.iter().map(|a| a.rtt.as_secs_f64() * 1000.0).collect();
        rtts.sort_by(f64::total_cmp);
        let median = match rtts.len() {
            0 => None,
            n if n % 2 == 1 => rtts.get(n / 2).copied(),
            n => Some((rtts[n / 2 - 1] + rtts[n / 2]) / 2.0),
        };
        TraceHop {
            ttl: self.ttl,
            class,
            addr: first.map(|a| a.from).filter(|_| class.keeps_addr()),
            sent: self.sent,
            answered: self.answers.len() as u8,
            kind: first.map(|a| a.kind),
            rtt_ms: median.map(|m| (m * 10.0).round() / 10.0),
            other: first.is_some_and(|f| self.answers.iter().any(|a| a.from != f.from)),
        }
    }
}

/// The state of the walk between two sends.
struct Walk {
    packets: u32,
    last_send: Option<Duration>,
}

impl Walk {
    /// Waits for the send gap and gives the timeout of the next echo, or the stop that comes first.
    async fn next_send<I: TraceIo>(&mut self, io: &mut I) -> Result<Duration, TraceStop> {
        if io.cancelled() {
            return Err(TraceStop::Cancelled);
        }
        if self.packets >= TRACE_MAX_PACKETS {
            return Err(TraceStop::MaxHops);
        }
        if let Some(wait) = self.last_send.map(|l| (l + TRACE_SEND_GAP).saturating_sub(io.elapsed())).filter(|w| !w.is_zero()) {
            if io.elapsed() + wait >= TRACE_MAX_DURATION {
                return Err(TraceStop::Timeout);
            }
            io.sleep(wait).await;
        }
        let left = TRACE_MAX_DURATION.saturating_sub(io.elapsed());
        if left.is_zero() {
            return Err(TraceStop::Timeout);
        }
        self.packets += 1;
        self.last_send = Some(io.elapsed());
        Ok(left.min(TRACE_PROBE_TIMEOUT))
    }
}

/// Walks TTL 1 to [`TRACE_MAX_HOPS`] with `io` and classifies each responder with `ctx`.
/// The walk stops `reached` at an echo reply, or at an "unreachable" from `target` itself (review
/// 0226 f6): the echo came to the target host, more TTLs get the same answer.
pub async fn walk<I: TraceIo>(io: &mut I, ctx: &HopCtx, target: Ipv4Addr) -> TraceOutcome {
    let mut w = Walk { packets: 0, last_send: None };
    let mut hops = Vec::new();
    let mut silent = 0u8;
    let mut error = None;
    let stop = 'ttl: {
        for ttl in 1..=TRACE_MAX_HOPS {
            let mut row = Row { ttl, sent: 0, answers: Vec::new() };
            let mut end = None;
            for _ in 0..TRACE_PROBES_PER_HOP {
                let timeout = match w.next_send(io).await {
                    Ok(t) => t,
                    Err(stop) => {
                        end = Some(stop);
                        break;
                    }
                };
                row.sent += 1;
                match io.probe(ttl, timeout).await {
                    Ok(Some(a)) => {
                        row.answers.push(a);
                        if a.kind == HopAnswer::EchoReply || (a.kind == HopAnswer::Unreachable && a.from == target) {
                            end = Some(TraceStop::Reached);
                            break;
                        }
                    }
                    Ok(None) => {}
                    Err(code) => {
                        (end, error) = (Some(TraceStop::Error), Some(code));
                        break;
                    }
                }
            }
            if row.sent > 0 {
                hops.push(row.hop(ctx));
            }
            if let Some(stop) = end {
                break 'ttl stop;
            }
            silent = if row.answers.is_empty() { silent + 1 } else { 0 };
            if silent >= TRACE_SILENT_STOP {
                break 'ttl TraceStop::Silent;
            }
        }
        TraceStop::MaxHops
    };
    TraceOutcome { stop, duration_ms: io.elapsed().as_millis() as u64, hops, packets: w.packets, error }
}

/// The real [`TraceIo`]: a new ping socket bound to the path per echo, the tokio clock.
struct IcmpIo<'a> {
    iface: &'a str,
    target: Ipv4Addr,
    start: tokio::time::Instant,
    cancel: &'a (dyn Fn() -> bool + Send + Sync),
}

impl TraceIo for IcmpIo<'_> {
    async fn probe(&mut self, ttl: u8, timeout: Duration) -> Result<Option<TtlAnswer>, &'static str> {
        let spec = EchoSpec { ttl: Some(ttl), ..EchoSpec::default() };
        Ok(match icmp::echo_detailed(self.iface, self.target, spec, timeout).await {
            EchoEnd::Reply { rtt } => Some(TtlAnswer { from: self.target, kind: HopAnswer::EchoReply, rtt }),
            EchoEnd::Icmp { from: Some(from), icmp_type, rtt, .. } => {
                let kind = match icmp_type {
                    icmp::ICMP_TIME_EXCEEDED => HopAnswer::TimeExceeded,
                    icmp::ICMP_DEST_UNREACH => HopAnswer::Unreachable,
                    _ => HopAnswer::Other,
                };
                Some(TtlAnswer { from, kind, rtt })
            }
            EchoEnd::Icmp { from: None, .. } | EchoEnd::Timeout => None,
            EchoEnd::LocalEmsgsize => return Err("emsgsize"),
            EchoEnd::Failed(code) => return Err(code),
        })
    }

    async fn sleep(&mut self, d: Duration) {
        tokio::time::sleep(d).await;
    }

    fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    fn cancelled(&self) -> bool {
        (self.cancel)()
    }
}

/// Traces the path `iface` towards `target`. `cancel` is read before each send.
pub async fn trace(iface: &str, target: Ipv4Addr, ctx: &HopCtx, cancel: &(dyn Fn() -> bool + Send + Sync)) -> TraceOutcome {
    let mut io = IcmpIo { iface, target, start: tokio::time::Instant::now(), cancel };
    walk(&mut io, ctx, target).await
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod tests;
