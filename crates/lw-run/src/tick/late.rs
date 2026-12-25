//! The echo sockets of the tick loop, IPv4 and IPv6, with the detail that only a probe of the tick keeps (task 0668,
//! collect only). The results are those of the plain probes, and nothing here waits.

use super::echo4::Echo4;
use crate::Ctx;
use crate::model::{ProbeResult, ReaderName};
use crate::reader_state::source_read;
use lw_sense::probe::dns6::Dns6Reply;
use lw_sense::probe::late::EchoAt;
use lw_sense::probe::v6::{Kernel, Net6};
use lw_sense::probe::{Echoed, icmp, icmp6};
use std::future::Future;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv6Addr, SocketAddrV6};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Real sockets, and what the echoes of the tick said.
#[derive(Default)]
pub(super) struct TickNet {
    said: Mutex<Said>,
}

/// What the echoes of one tick said beside their results.
#[derive(Default)]
struct Said {
    /// Whether the kernel gives the ICMP errors; a refusal of one socket is kept. `None`: no echo was sent.
    errors: Option<Result<(), ErrorKind>>,
}

impl TickNet {
    fn said(&self) -> MutexGuard<'_, Said> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, e: Echoed) -> ProbeResult {
        let mut said = self.said();
        said.errors = worst(said.errors, e.errors);
        e.result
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
        self.keep(icmp::ping_in_tick(iface, dst, timeout, at).await)
    }

    fn end_of_tick(&self, ctx: &Ctx) {
        let said = std::mem::take(&mut *self.said());
        if let Some(r) = said.errors {
            ctx.note_read(ReaderName::EchoErrors, None, source_read(cfg!(target_os = "linux"), r.map_err(Into::into)));
        }
    }
}

impl Net6 for TickNet {
    fn echo(&self, iface: &str, dst: Ipv6Addr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        Kernel.echo(iface, dst, timeout)
    }

    async fn echo_at(&self, iface: &str, dst: Ipv6Addr, timeout: Duration, at: EchoAt) -> ProbeResult {
        self.keep(icmp6::ping_in_tick(iface, dst, timeout, at).await)
    }

    fn connect(&self, iface: &str, dst: SocketAddrV6, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        Kernel.connect(iface, dst, timeout)
    }

    fn aaaa(&self, iface: &str, server: Ipv6Addr, name: &str, timeout: Duration) -> impl Future<Output = Dns6Reply> + Send {
        Kernel.aaaa(iface, server, name, timeout)
    }
}

#[cfg(test)]
#[path = "late_tests.rs"]
mod tests;
