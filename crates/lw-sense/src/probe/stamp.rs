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

use super::icmp::refusal::{Entry, IcmpError, Packet, Queues, Seen, role};
use super::late::{Asked, Hops};
use crate::model::ProbeRefusal;
use nix::sys::socket::{ControlMessageOwned, MsgFlags, SockaddrStorage, TimestampingFlag, recvmsg, setsockopt, sockopt};
use socket2::{Domain, Socket, Type};
use std::io;
use std::net::IpAddr;
use std::os::fd::AsRawFd;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::Interest;
use tokio::net::UdpSocket;

/// `SO_EE_ORIGIN_TIMESTAMPING` of `<linux/errqueue.h>`: the queue entry is a stamp, not an ICMP error.
const ORIGIN_TIMESTAMPING: u8 = 4;
/// `SO_EE_ORIGIN_ICMP` and `SO_EE_ORIGIN_ICMP6`: an ICMP error of the network for our packet.
const ORIGIN_ICMP: u8 = 2;
const ORIGIN_ICMP6: u8 = 3;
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

/// The time stamps of one echo socket, and for an echo of the tick the ICMP errors too: both are in one error queue.
/// One socket sends one echo, so an entry of another echo cannot be in its queue.
#[derive(Debug)]
pub(super) struct Stamps {
    on: bool,
    /// The kernel gives the ICMP errors to this socket (`IP_RECVERR`, `IPV6_RECVERR`).
    errors: bool,
    /// The kernel gives the TTL of the answer (`IP_RECVTTL`, `IPV6_RECVHOPLIMIT`).
    ttl: bool,
    seen: Seen,
}

impl Stamps {
    /// Asks for the stamps, before the send. On a refusal the probe continues without them.
    pub(super) fn ask(sock: &Socket) -> Self {
        Self::ask_for(sock, echo_flags())
    }

    pub(super) fn ask_for(sock: &Socket, flags: TimestampingFlag) -> Self {
        Self { on: setsockopt(sock, sockopt::Timestamping, &flags).is_ok(), errors: false, ttl: false, seen: Seen::default() }
    }

    /// As [`Self::ask`], and asks for the ICMP errors and the TTL, with the answers of the kernel to that.
    pub(super) fn ask_all(sock: &Socket) -> (Self, Asked) {
        let six = sock.domain().is_ok_and(|d| d == Domain::IPV6);
        let (errors, ttl) = if six {
            (setsockopt(sock, sockopt::Ipv6RecvErr, &true), setsockopt(sock, sockopt::Ipv6RecvHopLimit, &true))
        } else {
            (setsockopt(sock, sockopt::Ipv4RecvErr, &true), setsockopt(sock, sockopt::Ipv4RecvTtl, &true))
        };
        let [errors, ttl] = [errors, ttl].map(|r| r.map_err(|e| io::Error::from(e).kind()));
        (Self { errors: errors.is_ok(), ttl: ttl.is_ok(), ..Self::ask(sock) }, Asked { errors, ttl })
    }

    /// `UdpSocket::recv`, and the reply stamp and the TTL when there is one.
    pub(super) async fn recv(&mut self, sock: &UdpSocket, buf: &mut [u8]) -> io::Result<Packet> {
        if !self.on && !self.errors && !self.ttl {
            return sock.recv(buf).await.map(|len| Packet { len, stamp: None, ttl: None });
        }
        // `ERROR` as in `UdpSocket::recv`: an ICMP error (unreachable, refused) wakes only this interest.
        // The send stamp wakes it too, so this closure can run one time more and find no packet.
        sock.async_io(Interest::READABLE | Interest::ERROR, || {
            if self.errors { self.seen.next(&mut Kernel(sock), buf) } else { Kernel(sock).packet(buf) }
        })
        .await
    }

    /// The send stamp of the echo, from the error queue. Call it after the reply: the kernel queues
    /// the stamp in the send call, so it is there. An ICMP error in the queue does not hide it.
    pub(super) fn sent(&mut self, sock: &UdpSocket) -> Option<SystemTime> {
        if self.errors {
            self.seen.rest(&mut Kernel(sock));
            return self.seen.sent;
        }
        if !self.on {
            return None;
        }
        for _ in 0..MAX_QUEUE_READS {
            if let Entry::Sent(at) = Kernel(sock).entry()? {
                return Some(at);
            }
        }
        None
    }

    /// Who refused the echo so far; `hops`: the addresses that have a role.
    pub(super) fn refused(&mut self, sock: &UdpSocket, hops: &Hops) -> Option<ProbeRefusal> {
        if !self.errors {
            return None;
        }
        self.seen.rest(&mut Kernel(sock));
        let e = self.seen.refusal?;
        let own = sock.local_addr().ok().map(|a| a.ip());
        Some(ProbeRefusal { by: role(e.from, own, hops), icmp_type: e.icmp_type, code: e.code })
    }
}

/// The queues of a real socket.
struct Kernel<'a>(&'a UdpSocket);

impl Queues for Kernel<'_> {
    fn entry(&mut self) -> Option<Entry> {
        // An ICMP error has the TTL of its own packet too, before the error itself.
        let mut cmsg = nix::cmsg_space!([libc::timespec; 3], libc::c_int, libc::sock_extended_err, libc::sockaddr_in6);
        let flags = MsgFlags::MSG_ERRQUEUE | MsgFlags::MSG_DONTWAIT;
        // An error is an empty queue, or a socket that gives no stamp.
        let msg = recvmsg::<SockaddrStorage>(self.0.as_raw_fd(), &mut [], Some(&mut cmsg), flags).ok()?;
        Some(msg.cmsgs().map_or(Entry::Else, entry_of))
    }

    fn packet(&mut self, buf: &mut [u8]) -> io::Result<Packet> {
        let mut cmsg = nix::cmsg_space!([libc::timespec; 3], libc::c_int);
        let mut iov = [io::IoSliceMut::new(buf)];
        let msg = recvmsg::<SockaddrStorage>(self.0.as_raw_fd(), &mut iov, Some(&mut cmsg), MsgFlags::MSG_DONTWAIT)?;
        let mut packet = Packet { len: msg.bytes, stamp: None, ttl: None };
        for c in msg.cmsgs().into_iter().flatten() {
            packet.stamp = packet.stamp.or(software_stamp(&c));
            packet.ttl = packet.ttl.or(arrival_ttl(&c));
        }
        Ok(packet)
    }
}

/// What one entry of the error queue is.
fn entry_of(entry: impl Iterator<Item = ControlMessageOwned>) -> Entry {
    let entry: Vec<_> = entry.collect();
    if let Some(e) = entry.iter().find_map(icmp_error) {
        return Entry::Icmp(e);
    }
    send_stamp(entry.into_iter()).map_or(Entry::Else, Entry::Sent)
}

/// The ICMP error of a control message. `None` for a stamp, and for an error that this host made without a message.
fn icmp_error(c: &ControlMessageOwned) -> Option<IcmpError> {
    let (ee, from) = match c {
        ControlMessageOwned::Ipv4RecvErr(ee, from) => (ee, from.map(|a| IpAddr::from(u32::from_be(a.sin_addr.s_addr).to_be_bytes()))),
        ControlMessageOwned::Ipv6RecvErr(ee, from) => (ee, from.map(|a| IpAddr::from(a.sin6_addr.s6_addr))),
        _ => return None,
    };
    let v6 = match ee.ee_origin {
        ORIGIN_ICMP => false,
        ORIGIN_ICMP6 => true,
        _ => return None,
    };
    Some(IcmpError { v6, icmp_type: ee.ee_type, code: ee.ee_code, errno: i32::try_from(ee.ee_errno).ok()?, from })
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

/// The TTL or the hop limit with which the packet arrived. nix has no name for the message of IPv4.
fn arrival_ttl(c: &ControlMessageOwned) -> Option<u8> {
    let ttl = match c {
        ControlMessageOwned::Ipv6HopLimit(n) => *n,
        ControlMessageOwned::Unknown(u) if (u.cmsg_header.cmsg_level, u.cmsg_header.cmsg_type) == (libc::IPPROTO_IP, libc::IP_TTL) => {
            i32::from_ne_bytes(u.data_bytes.first_chunk().copied()?)
        }
        _ => return None,
    };
    u8::try_from(ttl).ok()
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
