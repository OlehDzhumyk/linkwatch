//! Kernel time stamps of one echo socket (`SO_TIMESTAMPING`, task 0641): Linux. The pair for the
//! other systems is `stamp_other.rs`. [`super::echo`] computes the host part from them.
//!
//! * The send stamp (`TX_SCHED`): the packet enters the queue of the interface. The kernel puts it
//!   in the error queue of the socket (`MSG_ERRQUEUE`), without the packet (`OPT_TSONLY`).
//! * The reply stamp (`RX_SOFTWARE`): the kernel got the reply from the driver. It is a control
//!   message of the reply.
//!
//! Both are `CLOCK_REALTIME`. A refusal or a missing stamp is `None` and never a probe error.
//!
//! Do not set `SO_TIMESTAMP` or `SO_TIMESTAMPNS` on these sockets: when the kernel has no stamp of
//! the arrival, it then makes one in the read call, and a slow host looks like "0 ms".

use nix::sys::socket::{ControlMessageOwned, MsgFlags, SockaddrStorage, TimestampingFlag, recvmsg, setsockopt, sockopt};
use socket2::{Domain, Socket, Type};
use std::io;
use std::os::fd::AsRawFd;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::Interest;
use tokio::net::UdpSocket;

/// `SO_EE_ORIGIN_TIMESTAMPING` of `<linux/errqueue.h>`: the queue entry is a stamp, not an ICMP error.
const ORIGIN_TIMESTAMPING: u8 = 4;
/// `SCM_TSTAMP_SCHED` of `<linux/errqueue.h>`: the stamp of the entry into the interface queue.
const TSTAMP_SCHED: u32 = 1;
/// The number (`OPT_ID`) of the only packet that an echo socket sends.
const FIRST_PACKET: u32 = 0;
/// Entries read from the error queue for one send stamp. One is usual; an ICMP error, or a stamp of
/// a second device layer (VLAN, bridge), can be there too.
const MAX_QUEUE_READS: usize = 4;

/// The stamps that an echo socket asks for. nix 0.32 has no name for `TX_SCHED`.
fn echo_flags() -> TimestampingFlag {
    TimestampingFlag::from_bits_retain(libc::SOF_TIMESTAMPING_TX_SCHED)
        | TimestampingFlag::SOF_TIMESTAMPING_OPT_ID
        | TimestampingFlag::SOF_TIMESTAMPING_OPT_TSONLY
        | receive_flags()
}

fn receive_flags() -> TimestampingFlag {
    TimestampingFlag::SOF_TIMESTAMPING_RX_SOFTWARE | TimestampingFlag::SOF_TIMESTAMPING_SOFTWARE
}

/// Keeps the reply stamps of the kernel on. The kernel turns them on in a later work item after the
/// first socket asks, and off after the last one closes. An echo socket lives for one echo, so
/// without this socket a fast reply of the router comes before the stamps are on.
#[derive(Debug)]
pub struct KeepOn {
    _sock: Socket,
}

impl KeepOn {
    /// `None` when the system refuses: the probes then have no host part, and nothing else changes.
    pub fn open() -> Option<Self> {
        match Self::ask() {
            Ok(keep) => Some(keep),
            Err(err) => {
                tracing::debug!(%err, "no kernel time stamps for the echo probes");
                None
            }
        }
    }

    fn ask() -> io::Result<Self> {
        let sock = Socket::new(Domain::IPV4, Type::DGRAM, None)?;
        setsockopt(&sock, sockopt::Timestamping, &receive_flags())?;
        Ok(Self { _sock: sock })
    }
}

/// The time stamps of one echo socket. One socket sends one echo, so a stamp of another echo cannot
/// be in its queue.
#[derive(Debug)]
pub(super) struct Stamps {
    on: bool,
}

impl Stamps {
    /// Asks for the stamps, before the send. On a refusal the probe continues without them.
    pub(super) fn ask(sock: &Socket) -> Self {
        Self::ask_for(sock, echo_flags())
    }

    pub(super) fn ask_for(sock: &Socket, flags: TimestampingFlag) -> Self {
        Self { on: setsockopt(sock, sockopt::Timestamping, &flags).is_ok() }
    }

    /// `UdpSocket::recv`, and the reply stamp when there is one.
    pub(super) async fn recv(&self, sock: &UdpSocket, buf: &mut [u8]) -> io::Result<(usize, Option<SystemTime>)> {
        if !self.on {
            return sock.recv(buf).await.map(|n| (n, None));
        }
        // `ERROR` as in `UdpSocket::recv`: an ICMP error (unreachable, refused) wakes only this interest.
        // The send stamp wakes it too, so this closure can run one time more and find no packet.
        sock.async_io(Interest::READABLE | Interest::ERROR, || {
            let mut cmsg = nix::cmsg_space!([libc::timespec; 3]);
            let mut iov = [io::IoSliceMut::new(buf)];
            let msg = recvmsg::<SockaddrStorage>(sock.as_raw_fd(), &mut iov, Some(&mut cmsg), MsgFlags::MSG_DONTWAIT)?;
            Ok((msg.bytes, msg.cmsgs().ok().and_then(|mut c| c.find_map(|c| software_stamp(&c)))))
        })
        .await
    }

    /// The send stamp of the echo, from the error queue. Call it after the reply: the kernel queues
    /// the stamp in the send call, so it is there. An ICMP error in the queue is passed over; the
    /// probe already has its result.
    pub(super) fn sent(&self, sock: &UdpSocket) -> Option<SystemTime> {
        if !self.on {
            return None;
        }
        for _ in 0..MAX_QUEUE_READS {
            let mut cmsg = nix::cmsg_space!([libc::timespec; 3], libc::sock_extended_err, libc::sockaddr_in6);
            let flags = MsgFlags::MSG_ERRQUEUE | MsgFlags::MSG_DONTWAIT;
            // An error is an empty queue, or a socket that gives no stamp.
            let msg = recvmsg::<SockaddrStorage>(sock.as_raw_fd(), &mut [], Some(&mut cmsg), flags).ok()?;
            if let Some(at) = msg.cmsgs().ok().and_then(send_stamp) {
                return Some(at);
            }
        }
        None
    }
}

/// The send stamp in one entry of the error queue: a stamp entry of the type `SCHED` for the first
/// packet. `None` for an ICMP error and for each other stamp.
fn send_stamp(entry: impl Iterator<Item = ControlMessageOwned>) -> Option<SystemTime> {
    let (mut at, mut ours) = (None, false);
    for c in entry {
        match c {
            ControlMessageOwned::Ipv4RecvErr(ee, _) | ControlMessageOwned::Ipv6RecvErr(ee, _) => {
                ours = ee.ee_origin == ORIGIN_TIMESTAMPING && ee.ee_info == TSTAMP_SCHED && ee.ee_data == FIRST_PACKET;
            }
            other => at = at.or(software_stamp(&other)),
        }
    }
    at.filter(|_| ours)
}

/// The software stamp of an `SCM_TIMESTAMPING` message. The kernel writes 0 for "no stamp".
fn software_stamp(c: &ControlMessageOwned) -> Option<SystemTime> {
    let ControlMessageOwned::ScmTimestampsns(t) = c else { return None };
    let since_epoch = Some(Duration::from(t.system)).filter(|d| !d.is_zero())?;
    UNIX_EPOCH.checked_add(since_epoch)
}

#[cfg(test)]
#[path = "stamp_tests.rs"]
mod tests;
