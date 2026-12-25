//! The pair of `stamp.rs` for a system with no time stamps of the kernel yet: each probe runs as
//! before and has no host part and no refusal.

use super::late::Hops;
use crate::model::ProbeRefusal;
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

/// A packet of the socket.
#[derive(Debug)]
pub(super) struct Packet {
    pub len: usize,
    pub stamp: Option<SystemTime>,
}

/// The time stamps of one echo socket: none.
#[derive(Debug)]
pub(super) struct Stamps(());

impl Stamps {
    pub(super) fn ask(_sock: &Socket) -> Self {
        Self(())
    }

    /// The ICMP errors are not read here.
    pub(super) fn ask_all(sock: &Socket) -> (Self, Result<(), io::ErrorKind>) {
        (Self::ask(sock), Err(io::ErrorKind::Unsupported))
    }

    pub(super) async fn recv(&mut self, sock: &UdpSocket, buf: &mut [u8]) -> io::Result<Packet> {
        sock.recv(buf).await.map(|len| Packet { len, stamp: None })
    }

    pub(super) fn refused(&mut self, _sock: &UdpSocket, _hops: &Hops) -> Option<ProbeRefusal> {
        None
    }

    pub(super) fn sent(&mut self, _sock: &UdpSocket) -> Option<SystemTime> {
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
        let (mut stamps, errors) = Stamps::ask_all(&sock);
        assert_eq!(errors, Err(io::ErrorKind::Unsupported));
        sock.bind(&std::net::SocketAddr::from(([127, 0, 0, 1], 0)).into()).unwrap();
        sock.connect(&sock.local_addr().unwrap()).unwrap();
        let sock = UdpSocket::from_std(sock.into()).unwrap();
        sock.send(b"to myself").await.unwrap();
        let mut buf = [0u8; 32];
        let p = stamps.recv(&sock, &mut buf).await.unwrap();
        assert_eq!((&buf[..p.len], p.stamp, stamps.sent(&sock)), (&b"to myself"[..], None, None));
        assert_eq!(stamps.refused(&sock, &Hops::default()), None);
    }
}
