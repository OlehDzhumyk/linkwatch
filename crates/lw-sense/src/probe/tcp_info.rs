//! `TCP_INFO` of our own open connections (task 0642, collect only): Linux. The pair for the other
//! systems is `tcp_info_other.rs`. [`super::tcp`] and [`super::tcp6`] take the time of the handshake
//! from it, `lw-speed` the counters of a download.
//!
//! It asks only a socket that the caller has open (`getsockopt`), never `sock_diag`: that one lists the
//! connections of every program.
//!
//! The answer is read by offset and not as `libc::tcp_info`, whose size follows the version of libc.
//! nix stops the program (`assert_eq!`) when the kernel gives another length than the type has. A
//! kernel gives the length that we ask for, or all that it has when that is less. So the length is
//! that of Linux 5.4, and [`kernel_gives_all`] asks one time before the first use. Each refusal is
//! `None`: "not read".

use crate::model::SpeedTcp;
use nix::sys::socket::getsockopt;
use nix::{getsockopt_impl, sockopt_impl};
use socket2::{Domain, Socket, Type};
use std::os::fd::AsFd;
use std::panic::{UnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

/// The length of `struct tcp_info` in Linux 5.4: up to `tcpi_rcv_ooopack` and `tcpi_snd_wnd`.
const LEN: usize = 232;
/// The first kernel that gives [`LEN`] bytes.
const MIN_KERNEL: (u32, u32) = (5, 4);
const RELEASE_FILE: &str = "/proc/sys/kernel/osrelease";

/// The offsets in `struct tcp_info` (`include/uapi/linux/tcp.h`). The kernel only adds at the end.
mod offset {
    pub(super) const RCV_MSS: usize = 20;
    pub(super) const PMTU: usize = 60;
    pub(super) const RTT: usize = 68;
    pub(super) const RCV_RTT: usize = 92;
    pub(super) const TOTAL_RETRANS: usize = 100;
    pub(super) const MIN_RTT: usize = 148;
    pub(super) const DATA_SEGS_IN: usize = 152;
    pub(super) const RCV_OOOPACK: usize = 224;
}

sockopt_impl!(
    /// The first [`LEN`] bytes of `TCP_INFO`.
    TcpInfo,
    GetOnly,
    libc::IPPROTO_TCP,
    libc::TCP_INFO,
    [u8; LEN]
);

/// The time of the kernel from SYN to SYN-ACK. Call it after the handshake, before any data. `None`:
/// not read, or the kernel sent the SYN again. Then the time counts from a later SYN, and the wait
/// for the first one would look like a slow host.
pub(super) fn handshake<S: AsFd>(sock: &S) -> Option<Duration> {
    read(sock)?.handshake()
}

/// The counters of the connection of a download. Call it at the end of the measurement, before the close.
pub fn of_download<S: AsFd>(sock: &S) -> Option<SpeedTcp> {
    read(sock)?.download()
}

fn read<S: AsFd>(sock: &S) -> Option<Info> {
    if !kernel_gives_all() {
        return None;
    }
    Info::parse(&getsockopt(sock, TcpInfo).ok()?)
}

/// True when this kernel gives [`LEN`] bytes. The answer cannot change while the kernel runs, so it is
/// asked one time.
fn kernel_gives_all() -> bool {
    static ANSWER: OnceLock<bool> = OnceLock::new();
    known_or_look(&ANSWER, Path::new(RELEASE_FILE))
}

/// The known answer, or a first look. A look with no answer is `false` for now and is not kept: the
/// next probe looks again.
fn known_or_look(answer: &OnceLock<bool>, release_file: &Path) -> bool {
    if let Some(known) = answer.get() {
        return *known;
    }
    let Some(all) = look(release_file) else { return false };
    *answer.get_or_init(|| {
        if !all {
            tracing::debug!("this kernel gives no full TCP_INFO: no host part of the TCP probes, no counters of a download");
        }
        all
    })
}

/// `None`: the release file cannot be read or there is no free socket (for example, too many open
/// files). That is a fault of this moment and says nothing about the kernel.
fn look(release_file: &Path) -> Option<bool> {
    let release = std::fs::read_to_string(release_file).ok()?;
    let sock = Socket::new(Domain::IPV4, Type::STREAM, None).ok()?;
    Some(release_is_new_enough(&release) && answers_in_full(|| getsockopt(&sock, TcpInfo)))
}

/// `6.8.0-45-generic` is 6.8. A text that is no kernel release is not new enough.
fn release_is_new_enough(release: &str) -> bool {
    let mut parts = release.trim().split(|c: char| !c.is_ascii_digit()).map(|n| n.parse::<u32>().ok());
    matches!((parts.next().flatten(), parts.next().flatten()), (Some(major), Some(minor)) if (major, minor) >= MIN_KERNEL)
}

/// The first call of an option. A kernel or a sandbox can give a new release and a short answer; the
/// stop of nix ends here then, and not in a probe.
fn answers_in_full<T>(ask: impl FnOnce() -> nix::Result<T> + UnwindSafe) -> bool {
    matches!(catch_unwind(ask), Ok(Ok(_)))
}

/// The values that linkwatch uses, as the kernel gives them. Times are in microseconds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Info {
    rtt: u32,
    min_rtt: u32,
    rcv_rtt: u32,
    /// Segments that this host sent again.
    total_retrans: u32,
    data_segs_in: u32,
    rcv_ooopack: u32,
    rcv_mss: u32,
    pmtu: u32,
}

impl Info {
    /// `None` for an answer that is shorter than [`LEN`]: a missing counter is never 0.
    fn parse(answer: &[u8]) -> Option<Self> {
        let all = answer.get(..LEN)?;
        let at = |from: usize| all.get(from..)?.first_chunk().copied().map(u32::from_ne_bytes);
        Some(Self {
            rtt: at(offset::RTT)?,
            min_rtt: at(offset::MIN_RTT)?,
            rcv_rtt: at(offset::RCV_RTT)?,
            total_retrans: at(offset::TOTAL_RETRANS)?,
            data_segs_in: at(offset::DATA_SEGS_IN)?,
            rcv_ooopack: at(offset::RCV_OOOPACK)?,
            rcv_mss: at(offset::RCV_MSS)?,
            pmtu: at(offset::PMTU)?,
        })
    }

    /// The kernel gives 0 when it has no round trip.
    fn handshake(self) -> Option<Duration> {
        (self.total_retrans == 0 && self.rtt > 0).then(|| Duration::from_micros(self.rtt.into()))
    }

    /// `None` when the kernel measured no round trip at all: it then gives the largest number.
    fn download(self) -> Option<SpeedTcp> {
        let ms = |micros: u32| f64::from(micros) / 1000.0;
        (self.min_rtt != u32::MAX).then(|| SpeedTcp {
            min_rtt_ms: ms(self.min_rtt),
            rcv_rtt_ms: (self.rcv_rtt > 0).then(|| ms(self.rcv_rtt)),
            out_of_order: self.rcv_ooopack,
            segments_in: self.data_segs_in,
            rcv_mss: self.rcv_mss,
            pmtu: self.pmtu,
        })
    }
}

#[cfg(test)]
#[path = "tcp_info_tests.rs"]
mod tests;
