//! Binds a probe socket to one interface (`SO_BINDTODEVICE`): Linux. The pair for the other systems
//! is `bind_other.rs`. Each probe binds here before it connects or sends, and a failed bind ends the
//! probe: an unbound probe would measure another path.

use super::err_code;
use socket2::Socket;
use tokio::net::TcpSocket;

/// Binds `sock` to `iface`; the error is a probe error code.
pub(super) fn bind_socket(sock: &Socket, iface: &str) -> Result<(), &'static str> {
    sock.bind_device(Some(iface.as_bytes())).map_err(|e| err_code(&e, "bind_failed"))
}

/// The same for a tokio TCP socket.
pub(super) fn bind_tcp(sock: &TcpSocket, iface: &str) -> Result<(), &'static str> {
    sock.bind_device(Some(iface.as_bytes())).map_err(|e| err_code(&e, "bind_failed"))
}
