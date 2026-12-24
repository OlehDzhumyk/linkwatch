//! TCP connect probe bound to one interface.
//!
//! A completed handshake and a refused connection (RST) both prove that the
//! host answered through this interface, so both count as `ok`.
//!
//! The host part (`host_ms`, task 0642) is the connect time without the time of the kernel from SYN to
//! SYN-ACK ([`super::tcp_info`]). A refused connection leaves no open socket, so it has none.

use super::bind::bind_tcp;
use super::{err_code, ms, tcp_info};
use crate::model::{ProbeResult, host_ms_step};
use std::io;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpSocket;
use tokio::time::{Instant, timeout};

/// Connects to `dst` through `iface` within `timeout`; RTT is the handshake time.
pub async fn connect(iface: &str, dst: SocketAddr, timeout_d: Duration) -> ProbeResult {
    let sock = match bound_socket(iface, &dst) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let start = Instant::now();
    match timeout(timeout_d, sock.connect(dst)).await {
        Ok(Ok(stream)) => connected(start.elapsed(), tcp_info::handshake(&stream)),
        Ok(Err(e)) if e.kind() == io::ErrorKind::ConnectionRefused => ProbeResult::ok(ms(start.elapsed())),
        Ok(Err(e)) => ProbeResult::fail(connect_code(&e)),
        Err(_) => ProbeResult::fail("timeout"),
    }
}

/// One stored step of `host_ms`. The kernel and our clock each cut to a whole unit, so the time of the
/// kernel can be longer than ours by less than this.
const ROUNDING: Duration = Duration::from_micros(10);

/// The result of a connection that took `took` in our program. `handshake`: the time of the kernel.
pub(super) fn connected(took: Duration, handshake: Option<Duration>) -> ProbeResult {
    let host_ms = handshake.filter(|kernel| *kernel < took + ROUNDING).map(|kernel| host_ms_step(ms(took.saturating_sub(kernel))));
    ProbeResult { host_ms, ..ProbeResult::ok(ms(took)) }
}

/// The code of a connect error. tokio gives the error of `connect(2)` and the one after the SYN
/// in one call, so the fallback is the code of an error after the SYN, which is loss; the known
/// local errnos keep their local codes ([`err_code`]; task 0500).
fn connect_code(e: &io::Error) -> &'static str {
    err_code(e, "tcp_failed")
}

/// Creates a TCP socket of the right family bound to `iface`.
pub fn bound_socket(iface: &str, dst: &SocketAddr) -> Result<TcpSocket, ProbeResult> {
    let sock = if dst.is_ipv4() { TcpSocket::new_v4() } else { TcpSocket::new_v6() }
        .map_err(|e| ProbeResult::fail(err_code(&e, "socket_failed")))?;
    bind_tcp(&sock, iface).map_err(ProbeResult::fail)?;
    Ok(sock)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0642: the host part is never negative (also not -0), and an impossible one is no field. The
    /// result of the probe is the same in each row.
    #[test]
    fn the_host_part_is_the_connect_time_without_the_time_of_the_kernel() {
        let rows = [
            ("a slow host", 60_000, Some(20_000), Some("40.0")),
            ("steps of 0.01 ms", 20_344, Some(20_000), Some("0.34")),
            ("equal", 20_000, Some(20_000), Some("0.0")),
            ("the kernel is longer by its rounding", 20_000, Some(20_009), Some("0.0")),
            ("the kernel is longer than a rounding", 20_000, Some(20_010), None),
            ("much longer", 20_000, Some(90_000), None),
            ("not read", 20_000, None, None),
        ];
        for (case, took, kernel, want) in rows {
            let r = connected(Duration::from_micros(took), kernel.map(Duration::from_micros));
            assert_eq!(r.host_ms.map(|h| format!("{h:?}")).as_deref(), want, "{case}");
            assert_eq!(ProbeResult { host_ms: None, ..r }, ProbeResult::ok(ms(Duration::from_micros(took))), "{case}");
        }
    }

    /// Task 0500: an error after the SYN left (reset, abort, protocol error) is an answer of the
    /// network: loss, never the local error of a socket that could not open.
    /// POSIX numbers, so Unix.
    #[cfg(unix)]
    #[test]
    fn a_connect_error_after_the_syn_is_loss() {
        use crate::probe::v6::counts_as_loss;
        for errno in [libc::ECONNRESET, libc::ECONNABORTED, libc::EPROTO, libc::EIO] {
            let r = ProbeResult::fail(connect_code(&io::Error::from_raw_os_error(errno)));
            assert!(counts_as_loss(&r), "errno {errno}: {r:?}");
        }
    }

    #[tokio::test]
    async fn missing_device_fails_cleanly() {
        let r = connect("nosuchif0", "127.0.0.1:9".parse().unwrap(), Duration::from_millis(200)).await;
        assert!(!r.ok);
        assert_eq!(r.err.as_deref(), Some("no_device"));
    }

    #[tokio::test]
    #[ignore = "needs real network on wlo1"]
    async fn real_connect() {
        let r = connect("wlo1", "1.1.1.1:443".parse().unwrap(), Duration::from_secs(1)).await;
        println!("tcp 1.1.1.1:443 {r:?}");
        assert!(r.ok);
        let r = connect("wlo1", "192.0.2.1:443".parse().unwrap(), Duration::from_millis(300)).await;
        println!("tcp 192.0.2.1:443 {r:?}");
        assert_eq!(r.err.as_deref(), Some("timeout"));
    }
}
