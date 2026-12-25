//! One echo on a connected socket: send, wait for our reply, and the part of the RTT that this host
//! took. [`super::icmp`] and [`super::icmp6`] use it; they differ only in the packet.
//!
//! # The host part (task 0641, collect only)
//!
//! The kernel stamps the echo when it enters the queue of the interface, and the reply when the
//! driver gives it to the kernel ([`super::stamp`]). With them:
//!
//! * part 1 = send stamp - our clock before the send call;
//! * part 6 = our clock after the read of the reply - reply stamp;
//! * `host_ms` = part 1 + part 6.
//!
//! **Clocks.** Both stamps are `CLOCK_REALTIME` (`ktime_get_real` in the kernel). So our side of each
//! part is `SystemTime`, the same clock, and each part is a difference of two values of one clock.
//! The RTT is a difference of two `Instant` values (`CLOCK_MONOTONIC`), as before. A value of one
//! clock is never subtracted from a value of the other; the two meet only as durations.
//!
//! The wall clock can step (NTP, a person). [`Readings::host_ms`] then gives no value, never a wrong
//! one. The result of the probe (`ok`, `rtt_ms`, `err`) never depends on a stamp.

//!
//! # The refusal (task 0668, collect only)
//!
//! An echo of the tick ([`echo_in_tick`]) reads the ICMP errors for it too, and stores who sent one. They change no
//! result ([`super::icmp::refusal`]).

use super::late::{Asked, EchoAt, Waiting, slept_ns};
use super::stamp::Stamps;
use super::v6::{Stage, code_at};
use super::{err_code, ms};
use crate::model::{ProbeResult, host_ms_step};
use socket2::{SockAddr, Socket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};
use tokio::net::UdpSocket;
use tokio::time::{Instant, timeout_at};

/// The largest difference between the length of the echo on the wall clock and on the monotonic
/// clock that is not a step. NTP turns the wall clock by at most 0.5 ms per second without a step,
/// and an echo waits 2 s at most in each preset (`probe_timeout_ms`).
const CLOCK_STEP: Duration = Duration::from_millis(1);

/// The end of a probe that starts now and waits up to `timeout`.
pub(super) fn deadline_after(timeout: Duration) -> Instant {
    Instant::now() + timeout
}

/// The echo answers that were not the answer to the echo of their socket, of every echo since the last reader took them.
pub static WRONG_TOKENS: AtomicU64 = AtomicU64::new(0);

/// What an echo of the tick gave.
#[derive(Debug)]
pub struct Echoed {
    /// The result, as [`super::icmp::ping`] gives it, and who refused the echo.
    pub result: ProbeResult,
    /// What the kernel said to the options. Both are refused when this host may not open an echo socket. `None`: no
    /// echo was sent for another cause, so nobody asked.
    pub asked: Option<Asked>,
    /// The TTL of the answer. `None`: no answer in time, or the kernel does not give it.
    pub ttl: Option<u8>,
    /// The echo left this host and its time limit passed without an answer: an answer can still come.
    pub waiting: Option<Waiting>,
}

/// Why an echo did not leave this host, with the error code of the probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NotSent {
    /// The kernel gave no echo socket for this path.
    Socket(&'static str),
    /// There is a socket, but not to this target.
    Target(&'static str),
}

impl NotSent {
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Socket(code) | Self::Target(code) => code,
        }
    }
}

/// Connects the echo socket to its target. This sends nothing.
pub(super) fn connect(sock: Socket, dst: &SockAddr) -> Result<Socket, NotSent> {
    sock.connect(dst).map_err(|e| NotSent::Target(err_code(&e, "connect_failed")))?;
    Ok(sock)
}

impl Echoed {
    /// Only a host that may not open the socket has no detail for this cause. A path without a device or a route, and one
    /// target that is refused, say nothing about the options.
    pub(super) fn not_sent(why: NotSent) -> Self {
        let no = Err(std::io::ErrorKind::PermissionDenied);
        let asked = (why == NotSent::Socket("permission")).then_some(Asked { errors: no, ttl: no });
        Self { result: ProbeResult::fail(why.code()), asked, ttl: None, waiting: None }
    }
}

/// Sends `pkt` on the connected `sock` and waits until `deadline` for the packet that `is_ours`
/// accepts.
pub(super) async fn echo(sock: Socket, pkt: &[u8], deadline: Instant, is_ours: impl Fn(&[u8]) -> bool) -> ProbeResult {
    let stamps = Stamps::ask(&sock);
    echo_with(stamps, sock, pkt, deadline, is_ours).await
}

async fn echo_with(mut stamps: Stamps, sock: Socket, pkt: &[u8], deadline: Instant, is_ours: impl Fn(&[u8]) -> bool) -> ProbeResult {
    match UdpSocket::from_std(sock.into()) {
        Ok(sock) => echo_on(&mut stamps, &sock, pkt, deadline, &is_ours).await.0,
        Err(e) => ProbeResult::fail(err_code(&e, "socket_failed")),
    }
}

/// As [`echo`], with the refusal; `at`: which echo of the tick it is.
pub(super) async fn echo_in_tick(
    sock: Socket,
    pkt: &[u8],
    deadline: Instant,
    is_ours: impl Fn(&[u8]) -> bool + Send + Sync + 'static,
    at: EchoAt,
) -> Echoed {
    let (mut stamps, asked) = Stamps::ask_all(&sock);
    let sock = match UdpSocket::from_std(sock.into()) {
        Ok(s) => s,
        Err(e) => return Echoed::not_sent(NotSent::Target(err_code(&e, "socket_failed"))),
    };
    let (begin, slept_ns) = (Instant::now(), slept_ns());
    let (result, end) = echo_on(&mut stamps, &sock, pkt, deadline, &is_ours).await;
    let refused = stamps.refused(&sock, &at.hops);
    let ttl = if let End::Answer(ttl) = end { ttl } else { None };
    let waiting = matches!(end, End::Limit).then(|| Waiting { sock, stamps, is_ours: Box::new(is_ours), begin, slept_ns });
    Echoed { result: ProbeResult { refused, ..result }, asked: Some(asked), ttl, waiting }
}

/// What ended an echo.
enum End {
    /// Its answer, with the TTL.
    Answer(Option<u8>),
    /// Its time limit after the send: an answer can still come.
    Limit,
    Error,
}

async fn echo_on(
    stamps: &mut Stamps,
    sock: &UdpSocket,
    pkt: &[u8],
    deadline: Instant,
    is_ours: &impl Fn(&[u8]) -> bool,
) -> (ProbeResult, End) {
    let (begin, start) = (Instant::now(), SystemTime::now());
    match timeout_at(deadline, sock.send(pkt)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => return (ProbeResult::fail(code_at(Stage::Send, &e)), End::Error),
        Err(_) => return (ProbeResult::fail("timeout"), End::Error),
    }
    let sent = SystemTime::now();
    let mut buf = [0u8; 256];
    loop {
        match timeout_at(deadline, stamps.recv(sock, &mut buf)).await {
            Ok(Ok(p)) => {
                if is_ours(buf.get(..p.len).unwrap_or_default()) {
                    let (read, rtt) = (SystemTime::now(), begin.elapsed());
                    let send_stamp = stamps.sent(sock);
                    let host_ms = Readings { rtt, start, sent, read, send_stamp, reply_stamp: p.stamp }.host_ms();
                    return (ProbeResult { host_ms, ..ProbeResult::ok(ms(rtt)) }, End::Answer(p.ttl));
                }
                WRONG_TOKENS.fetch_add(1, Ordering::Relaxed);
            }
            Ok(Err(e)) => return (ProbeResult::fail(code_at(Stage::Recv, &e)), End::Error),
            Err(_) => return (ProbeResult::fail("timeout"), End::Limit),
        }
    }
}

/// The times of one answered echo. All but `rtt` are wall clock.
#[derive(Debug, Clone, Copy)]
struct Readings {
    /// Monotonic clock.
    rtt: Duration,
    /// Our clock before the send call, after it, and after the read of the reply.
    start: SystemTime,
    sent: SystemTime,
    read: SystemTime,
    /// The stamps of the kernel.
    send_stamp: Option<SystemTime>,
    reply_stamp: Option<SystemTime>,
}

impl Readings {
    /// The part of the RTT that this host took, in ms. `None` when a stamp is missing or a value is
    /// impossible (the state table of task 0641).
    fn host_ms(&self) -> Option<f64> {
        let (send_stamp, reply_stamp) = (self.send_stamp?, self.reply_stamp?);
        let on_wall_clock = self.read.duration_since(self.start).ok()?;
        if on_wall_clock.abs_diff(self.rtt) > CLOCK_STEP {
            return None; // The wall clock stepped during the echo.
        }
        if send_stamp > self.sent {
            // The packet waited for the ARP or NDP answer of the router: that is the network.
            return None;
        }
        // `duration_since` fails for a negative part.
        let before_queue = send_stamp.duration_since(self.start).ok()?;
        let before_read = self.read.duration_since(reply_stamp).ok()?;
        let host = before_queue + before_read;
        (host <= self.rtt).then(|| host_ms_step(host.as_secs_f64() * 1000.0))
    }
}

#[cfg(test)]
#[path = "echo_tests.rs"]
mod tests;
