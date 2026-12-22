//! The socket error queue of a ping socket (`IP_RECVERR` + `MSG_ERRQUEUE`) and the option of the path
//! MTU probe: Linux. The pair for the other systems is `errqueue_other.rs`.

use super::{EchoEnd, TOKEN_LEN, is_our_reply};
use socket2::Socket;
use std::net::Ipv4Addr;
use std::os::fd::AsRawFd;
use tokio::io::Interest;
use tokio::net::UdpSocket;
use tokio::time::Instant;

/// `SO_EE_ORIGIN_ICMP` from `<linux/errqueue.h>`.
const SO_EE_ORIGIN_ICMP: u8 = 2;

/// `IP_MTU_DISCOVER` of `<linux/in.h>`; nix 0.32 has no option for it, its macro makes one.
mod pmtu_opt {
    use nix::{setsockopt_impl, sockopt_impl};
    sockopt_impl!(IpMtuDiscover, SetOnly, libc::IPPROTO_IP, libc::IP_MTU_DISCOVER, usize);
}

/// The error queue of one ping socket is on. Only [`ErrQueue::enable`] makes a value.
///
/// Do not ask for kernel time stamps ([`super::super::stamp`]) on this socket: they come in the same
/// queue, [`recv_errqueue`] has no room for them, and the read would stop before an ICMP error.
pub(super) struct ErrQueue(());

impl ErrQueue {
    /// Turns the error queue of `sock` on, before the send. `probe_pmtu`: see [`super::EchoSpec`].
    /// The error is a probe error code.
    pub(super) fn enable(sock: &Socket, probe_pmtu: bool) -> Result<Self, &'static str> {
        use nix::sys::socket::{setsockopt, sockopt};
        if probe_pmtu && setsockopt(sock, pmtu_opt::IpMtuDiscover, &(libc::IP_PMTUDISC_PROBE as usize)).is_err() {
            return Err("socket_failed");
        }
        if setsockopt(sock, sockopt::Ipv4RecvErr, &true).is_err() {
            return Err("socket_failed");
        }
        Ok(Self(()))
    }

    /// Reads the error queue and the socket until our reply or an ICMP error that quotes our echo.
    pub(super) async fn wait_answer(&self, afd: &UdpSocket, seq: u16, token: &[u8; TOKEN_LEN], start: Instant) -> EchoEnd {
        use nix::sys::socket::{MsgFlags, recv};
        let fd = afd.as_raw_fd();
        let mut buf = [0u8; 256];
        loop {
            if afd.ready(Interest::READABLE | Interest::ERROR).await.is_err() {
                return EchoEnd::Failed("recv_failed");
            }
            // Error queue first: a pending error would also fail a plain recv.
            while let Some(msg) = recv_errqueue(fd) {
                let quoted_seq = msg.data.get(6..8).map(|b| u16::from_be_bytes([b[0], b[1]]));
                if quoted_seq.is_none_or(|s| s == seq) && msg.origin == SO_EE_ORIGIN_ICMP {
                    let (from, icmp_type, code, info) = (msg.offender, msg.icmp_type, msg.code, msg.info);
                    return EchoEnd::Icmp { from, icmp_type, code, info, rtt: start.elapsed() };
                }
            }
            // Bounded: a socket that keeps returning errors must not spin this task.
            for _ in 0..64 {
                match recv(fd, &mut buf, MsgFlags::MSG_DONTWAIT) {
                    Ok(n) => {
                        if is_our_reply(&buf[..n.min(buf.len())], seq, token) {
                            return EchoEnd::Reply { rtt: start.elapsed() };
                        }
                    }
                    Err(nix::errno::Errno::EAGAIN) => break,
                    // Pending socket error (already handled via the queue): retry.
                    Err(_) => continue,
                }
            }
            // Both queues drained to EAGAIN: clear readiness and wait for the next event.
            let _ = afd.try_io(Interest::READABLE | Interest::ERROR, || Err::<(), _>(std::io::ErrorKind::WouldBlock.into()));
        }
    }
}

/// One message from the socket error queue.
#[derive(Debug, PartialEq)]
struct ErrQueueMsg {
    origin: u8,
    icmp_type: u8,
    code: u8,
    /// `ee_info`: the next-hop MTU of a "fragmentation needed".
    info: u32,
    offender: Option<Ipv4Addr>,
    /// Quoted original datagram (our ICMP header + payload).
    data: Vec<u8>,
}

/// Reads one message from the error queue; `None` when empty or on error.
fn recv_errqueue(fd: std::os::fd::RawFd) -> Option<ErrQueueMsg> {
    use nix::sys::socket::{ControlMessageOwned, MsgFlags, SockaddrIn, recvmsg};
    let mut data = [0u8; 256];
    let mut cmsg = nix::cmsg_space!(libc::sock_extended_err, libc::sockaddr_in);
    let mut iov = [std::io::IoSliceMut::new(&mut data)];
    let msg = recvmsg::<SockaddrIn>(fd, &mut iov, Some(&mut cmsg), MsgFlags::MSG_ERRQUEUE | MsgFlags::MSG_DONTWAIT).ok()?;
    let n = msg.bytes;
    let mut found = None;
    for c in msg.cmsgs().ok()? {
        if let ControlMessageOwned::Ipv4RecvErr(ee, addr) = c {
            let offender =
                addr.filter(|a| i32::from(a.sin_family) == libc::AF_INET).map(|a| Ipv4Addr::from(u32::from_be(a.sin_addr.s_addr)));
            found = Some((ee.ee_origin, ee.ee_type, ee.ee_code, ee.ee_info, offender));
        }
    }
    let (origin, icmp_type, code, info, offender) = found?;
    Some(ErrQueueMsg { origin, icmp_type, code, info, offender, data: data[..n.min(256)].to_vec() })
}
