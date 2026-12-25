//! The echo sockets of the tick loop, IPv4 and IPv6, with the detail that only a probe of the tick keeps (task 0668,
//! collect only). The results are those of the plain probes.
//!
//! An echo without an answer at its time limit goes to a task of its own, which waits [`LATE_WINDOW`] more. The tick never
//! waits for it: it takes what is ready. The tasks end with the [`TickNet`], so a stop or a new session waits for none.

use super::echo4::Echo4;
use super::limits::{LATE_SOCKETS, LATE_WINDOW};
use crate::Ctx;
use crate::clock::mono_ns;
use crate::model::{LateReply, ProbeResult, ReaderName};
use crate::reader_state::source_read;
use chrono::{DateTime, Utc};
use lw_sense::probe::dns6::Dns6Reply;
use lw_sense::probe::late::EchoAt;
use lw_sense::probe::v6::{Kernel, Net6};
use lw_sense::probe::{Echoed, icmp, icmp6};
use std::future::Future;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv6Addr, SocketAddrV6};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::task::JoinSet;

mod keeper;
#[cfg(test)]
mod tests;
use keeper::Keeper;

/// The echoes whose late answer nobody waited for, since the counters took them: [`LATE_SOCKETS`] sockets waited already.
pub(crate) static LATE_UNWATCHED: AtomicU64 = AtomicU64::new(0);

/// Real sockets, and what the echoes said beside their results.
#[derive(Default)]
pub(super) struct TickNet {
    said: Mutex<Said>,
}

#[derive(Default)]
struct Said {
    /// The start of the tick.
    tick: DateTime<Utc>,
    /// Whether the kernel gives the ICMP errors in this tick; a refusal of one socket is kept. `None`: no echo was sent.
    errors: Option<Result<(), ErrorKind>>,
    /// The same for the TTL of the answers.
    ttl: Option<Result<(), ErrorKind>>,
    /// The TTL of each answer in time of this tick.
    ttls: Vec<Arrived>,
    /// The waits for a late answer; each one ends after [`LATE_WINDOW`]. A drop ends them all.
    waits: JoinSet<Option<LateReply>>,
    /// The late answers since the end of the last tick.
    replies: Vec<LateReply>,
    keeper: Keeper,
}

/// The TTL of one answer.
struct Arrived {
    iface: String,
    at: EchoAt,
    from: IpAddr,
    /// The start of the tick that sent the echo.
    tick: DateTime<Utc>,
    ttl: u8,
}

impl Said {
    /// Takes the waits that ended.
    fn reap(&mut self) {
        while let Some(done) = self.waits.try_join_next() {
            self.replies.extend(done.ok().flatten());
        }
    }

    /// Waits for the answer to an echo in a task of its own, when there is a place.
    fn wait_for(&mut self, iface: &str, at: EchoAt, answer: impl Future<Output = Option<f64>> + Send + 'static) {
        self.reap();
        if self.waits.len() >= LATE_SOCKETS {
            LATE_UNWATCHED.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let (iface, tick) = (iface.to_string(), self.tick);
        self.waits.spawn(async move {
            let rtt_ms = answer.await?;
            Some(LateReply { iface, probe: at.probe, index: at.index, tick, rtt_ms, left_out: None })
        });
    }
}

impl TickNet {
    fn said(&self) -> MutexGuard<'_, Said> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, iface: &str, dst: IpAddr, at: EchoAt, e: Echoed) -> ProbeResult {
        let mut said = self.said();
        said.errors = worst(said.errors, e.asked.map(|a| a.errors));
        said.ttl = worst(said.ttl, e.asked.map(|a| a.ttl));
        let tick = said.tick;
        said.ttls.extend(e.ttl.map(|ttl| Arrived { iface: iface.to_string(), at, from: dst, tick, ttl }));
        if let Some(w) = e.waiting {
            said.wait_for(iface, at, w.answer(LATE_WINDOW));
        }
        e.result
    }

    /// Stores the changes of the TTL, and the late answers that are here.
    fn store_events(&self, ctx: &Ctx) {
        let mut said = self.said();
        said.reap();
        let now = mono_ns();
        ctx.emit_all(said.keeper.due(now));
        for a in std::mem::take(&mut said.ttls) {
            if let Some(ev) = said.keeper.ttl(&a, now) {
                ctx.emit(ev);
            }
        }
        for reply in std::mem::take(&mut said.replies) {
            if let Some(ev) = said.keeper.late(reply, now) {
                ctx.emit(ev);
            }
        }
    }
}

/// A refusal before a success: one socket without the option is a probe without its detail.
fn worst(a: Option<Result<(), ErrorKind>>, b: Option<Result<(), ErrorKind>>) -> Option<Result<(), ErrorKind>> {
    match (a, b) {
        (Some(Err(e)), _) | (_, Some(Err(e))) => Some(Err(e)),
        (a, b) => a.or(b),
    }
}

impl Echo4 for TickNet {
    fn echo4(&self, iface: &str, dst: IpAddr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        Kernel.echo4(iface, dst, timeout)
    }

    async fn echo4_at(&self, iface: &str, dst: IpAddr, timeout: Duration, at: EchoAt) -> ProbeResult {
        self.keep(iface, dst, at, icmp::ping_in_tick(iface, dst, timeout, at).await)
    }

    fn start_of_tick(&self, at: DateTime<Utc>) {
        self.said().tick = at;
    }

    fn end_of_tick(&self, ctx: &Ctx) {
        let (errors, ttl) = {
            let mut said = self.said();
            (said.errors.take(), said.ttl.take())
        };
        for (reader, asked) in [(ReaderName::EchoErrors, errors), (ReaderName::EchoTtl, ttl)] {
            if let Some(r) = asked {
                ctx.note_read(reader, None, source_read(cfg!(target_os = "linux"), r.map_err(Into::into)));
            }
        }
        self.store_events(ctx);
    }

    fn end_of_run(&self, ctx: &Ctx) {
        self.store_events(ctx);
        ctx.emit_all(self.said().keeper.flush());
    }
}

impl Net6 for TickNet {
    fn echo(&self, iface: &str, dst: Ipv6Addr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        Kernel.echo(iface, dst, timeout)
    }

    async fn echo_at(&self, iface: &str, dst: Ipv6Addr, timeout: Duration, at: EchoAt) -> ProbeResult {
        self.keep(iface, dst.into(), at, icmp6::ping_in_tick(iface, dst, timeout, at).await)
    }

    fn connect(&self, iface: &str, dst: SocketAddrV6, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        Kernel.connect(iface, dst, timeout)
    }

    fn aaaa(&self, iface: &str, server: Ipv6Addr, name: &str, timeout: Duration) -> impl Future<Output = Dns6Reply> + Send {
        Kernel.aaaa(iface, server, name, timeout)
    }
}
