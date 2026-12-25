//! What an echo of the tick has more than another echo (task 0668): its place, the hops that it can name in a refusal, and
//! the wait for an answer after the time limit.

use super::ms;
use super::stamp::Stamps;
use crate::clock::{boot_ns, mono_ns};
use crate::model::EchoKind;
use std::io::ErrorKind;
use std::net::IpAddr;
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::time::{Instant, timeout_at};

/// The host slept during the echo when the clock that counts the sleep moved this much more than the other one: the RTT is
/// then not that of the network. The two reads of the clocks are some microseconds apart.
const SLEPT_NS: u64 = 100_000_000;
/// Errors and packets of others that one wait passes over. A flood ends the wait, and not the time of the processor.
const MAX_PASSED: usize = 64;

/// The addresses that a path knows, to give the sender of a refusal its role. They are never stored with it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hops {
    pub gateway: Option<IpAddr>,
    pub isp_hop: Option<IpAddr>,
}

/// Which echo of the tick a probe is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EchoAt {
    pub probe: EchoKind,
    /// The place of the target in its list, from 0.
    pub index: u32,
    pub hops: Hops,
}

impl EchoAt {
    pub fn new(probe: EchoKind, index: usize, hops: Hops) -> Self {
        Self { probe, index: u32::try_from(index).unwrap_or(u32::MAX), hops }
    }
}

/// What the kernel said to the two options that only an echo of the tick asks for. A refused option changes no result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    /// The ICMP errors: `IP_RECVERR`, `IPV6_RECVERR`.
    pub errors: Result<(), ErrorKind>,
    /// The TTL of the answer: `IP_RECVTTL`, `IPV6_RECVHOPLIMIT`.
    pub ttl: Result<(), ErrorKind>,
}

/// The time by which the host slept since it started.
pub(super) fn slept_ns() -> u64 {
    boot_ns().saturating_sub(mono_ns())
}

/// The check for the answer to one echo.
type IsOurs = Box<dyn Fn(&[u8]) -> bool + Send>;

/// An echo that had no answer at its time limit, with its open socket. A drop closes the socket.
pub struct Waiting {
    pub(super) sock: UdpSocket,
    pub(super) stamps: Stamps,
    pub(super) is_ours: IsOurs,
    /// The send of the echo.
    pub(super) begin: Instant,
    /// [`slept_ns`] at the send.
    pub(super) slept_ns: u64,
}

impl std::fmt::Debug for Waiting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Waiting").field("begin", &self.begin).finish_non_exhaustive()
    }
}

impl Waiting {
    /// The RTT of the answer in ms, when it comes in the time `window` from now. `None`: no answer, or the host slept
    /// between the send and the answer. An error is no answer, and one can still come after it.
    pub async fn answer(self, window: Duration) -> Option<f64> {
        let until = Instant::now() + window;
        let Self { sock, mut stamps, is_ours, begin, slept_ns: before } = self;
        let mut buf = [0u8; 256];
        for _ in 0..MAX_PASSED {
            let got = timeout_at(until, stamps.recv(&sock, &mut buf)).await.ok()?;
            if got.is_ok_and(|p| is_ours(buf.get(..p.len).unwrap_or_default())) {
                let rtt = begin.elapsed();
                return (slept_ns().abs_diff(before) < SLEPT_NS).then(|| ms(rtt));
            }
        }
        None
    }
}
