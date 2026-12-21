//! The pair of `bind.rs` for a system with no bind to an interface yet: each bind fails with the
//! local code `bind_failed`, so no probe is sent and nothing counts as loss.

use socket2::Socket;
use tokio::net::TcpSocket;

const NO_BIND: &str = "bind_failed";

pub(super) fn bind_socket(_sock: &Socket, _iface: &str) -> Result<(), &'static str> {
    Err(NO_BIND)
}

pub(super) fn bind_tcp(_sock: &TcpSocket, _iface: &str) -> Result<(), &'static str> {
    Err(NO_BIND)
}

/// Portable code, so the Linux CI runs this test.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::is_local_error;
    use socket2::{Domain, Type};

    #[test]
    fn no_bind_is_a_local_error() {
        let udp = Socket::new(Domain::IPV4, Type::DGRAM, None).unwrap();
        let tcp = TcpSocket::new_v4().unwrap();
        for r in [bind_socket(&udp, "lo"), bind_tcp(&tcp, "lo")] {
            assert_eq!(r, Err("bind_failed"));
            assert!(r.is_err_and(is_local_error));
        }
    }
}
