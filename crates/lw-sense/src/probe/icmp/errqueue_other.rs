//! The pair of `errqueue.rs` for a system without the Linux error queue: `enable` fails before the
//! send, and the type has no value, so no call can give an answer that was not read.

use super::{EchoEnd, TOKEN_LEN};
use socket2::Socket;
use std::convert::Infallible;
use tokio::net::UdpSocket;
use tokio::time::Instant;

/// The error queue of a ping socket: Linux only.
#[derive(Debug)]
pub(super) struct ErrQueue(Infallible);

impl ErrQueue {
    pub(super) fn enable(_sock: &Socket, _probe_pmtu: bool) -> Result<Self, &'static str> {
        Err("socket_failed")
    }

    #[cfg_attr(target_os = "linux", expect(dead_code, reason = "Linux compiles this pair only for its test"))]
    pub(super) async fn wait_answer(&self, _afd: &UdpSocket, _seq: u16, _token: &[u8; TOKEN_LEN], _start: Instant) -> EchoEnd {
        match self.0 {}
    }
}

/// Portable code, so the Linux CI runs this test.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::is_local_error;
    use socket2::{Domain, Type};

    #[test]
    fn no_error_queue_is_a_local_error() {
        let sock = Socket::new(Domain::IPV4, Type::DGRAM, None).unwrap();
        for probe_pmtu in [false, true] {
            assert!(ErrQueue::enable(&sock, probe_pmtu).is_err_and(is_local_error));
        }
    }
}
