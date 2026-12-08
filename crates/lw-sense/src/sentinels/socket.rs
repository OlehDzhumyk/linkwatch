//! The `NETLINK_KOBJECT_UEVENT` socket, joined to the group of the kernel's own events. Reading it
//! needs no permission. Every receive has a timeout.

use super::Source;
use super::limits::{RECV_BUF, RECV_TIMEOUT, SOCKET_BUF};
use crate::rtnl_events::Received;
use anyhow::{Context, Result};
use nix::errno::Errno;
use nix::sys::socket::{MsgFlags, recv, setsockopt, sockopt};
use std::io;
use std::os::fd::AsRawFd;

/// The multicast group of the events that the kernel sends (`udevd` sends on group 2).
const KERNEL_GROUP: u32 = 1;

/// The subscribed socket.
pub struct Socket {
    sock: netlink_sys::Socket,
    buf: Vec<u8>,
}

impl Socket {
    pub(super) fn open() -> Result<Self> {
        let mut sock = netlink_sys::Socket::new(netlink_sys::protocols::NETLINK_KOBJECT_UEVENT).context("cannot open the uevent socket")?;
        sock.bind(&netlink_sys::SocketAddr::new(0, KERNEL_GROUP)).context("cannot bind the uevent socket")?;
        // Both parts: a zero timeout would wait for ever.
        let tv = nix::sys::time::TimeVal::new(RECV_TIMEOUT.as_secs().try_into().unwrap_or(1), RECV_TIMEOUT.subsec_micros().into());
        setsockopt(&sock, sockopt::ReceiveTimeout, &tv).map_err(io::Error::from).context("cannot set the uevent timeout")?;
        // A smaller buffer still works; a loss then shows as a `gap`.
        let _ = sock.set_rx_buf_sz(SOCKET_BUF);
        Ok(Self { sock, buf: vec![0; RECV_BUF] })
    }
}

impl Source for Socket {
    fn receive(&mut self) -> Result<Received> {
        // `MSG_TRUNC` gives the real length of a datagram that did not fit.
        match recv(self.sock.as_raw_fd(), &mut self.buf, MsgFlags::MSG_TRUNC) {
            Ok(n) => Ok(self.buf.get(..n).map_or(Received::Overrun, |d| Received::Datagram(d.to_vec()))),
            Err(Errno::EAGAIN | Errno::EINTR) => Ok(Received::Idle),
            Err(Errno::ENOBUFS) => Ok(Received::Overrun),
            Err(e) => Err(io::Error::from(e)).context("uevent receive failed"),
        }
    }

    fn now_ns(&self) -> u64 {
        crate::clock::mono_ns()
    }
}
