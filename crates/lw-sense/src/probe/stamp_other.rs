//! The pair of `stamp.rs` for a system with no time stamps of the kernel yet: each probe runs as
//! before and has no host part.

use socket2::Socket;
use std::io;
use std::time::SystemTime;
use tokio::net::UdpSocket;

/// Keeps the stamps of the kernel on: Linux only.
#[derive(Debug)]
pub struct KeepOn(());

impl KeepOn {
    pub fn open() -> Option<Self> {
        None
    }
}

/// The time stamps of one echo socket: none.
#[derive(Debug)]
pub(super) struct Stamps(());

impl Stamps {
    pub(super) fn ask(_sock: &Socket) -> Self {
        Self(())
    }

    pub(super) async fn recv(&self, sock: &UdpSocket, buf: &mut [u8]) -> io::Result<(usize, Option<SystemTime>)> {
        sock.recv(buf).await.map(|n| (n, None))
    }

    pub(super) fn sent(&self, _sock: &UdpSocket) -> Option<SystemTime> {
        None
    }
}

/// Portable code, so the Linux CI runs this test.
#[cfg(test)]
mod tests {
    use super::*;
    use socket2::{Domain, Type};

    #[tokio::test]
    async fn a_reply_without_stamps_is_read_as_before() {
        assert!(KeepOn::open().is_none());
        let sock = Socket::new(Domain::IPV4, Type::DGRAM, None).unwrap();
        sock.set_nonblocking(true).unwrap();
        let stamps = Stamps::ask(&sock);
        sock.bind(&std::net::SocketAddr::from(([127, 0, 0, 1], 0)).into()).unwrap();
        sock.connect(&sock.local_addr().unwrap()).unwrap();
        let sock = UdpSocket::from_std(sock.into()).unwrap();
        sock.send(b"to myself").await.unwrap();
        let mut buf = [0u8; 32];
        let (n, at) = stamps.recv(&sock, &mut buf).await.unwrap();
        assert_eq!((&buf[..n], at, stamps.sent(&sock)), (&b"to myself"[..], None, None));
    }
}
