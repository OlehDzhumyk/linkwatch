//! TCP connect probe bound to one interface.
//!
//! A completed handshake and a refused connection (RST) both prove that the
//! host answered through this interface, so both count as `ok`.

use super::bind::bind_tcp;
use super::{err_code, ms};
use crate::model::ProbeResult;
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
        Ok(Ok(_stream)) => ProbeResult::ok(ms(start.elapsed())),
        Ok(Err(e)) if e.kind() == io::ErrorKind::ConnectionRefused => ProbeResult::ok(ms(start.elapsed())),
        Ok(Err(e)) => ProbeResult::fail(connect_code(&e)),
        Err(_) => ProbeResult::fail("timeout"),
    }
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
