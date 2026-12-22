//! The `NETLINK_ROUTE` sockets: one subscribed to the multicast groups, and a short-lived one for
//! each snapshot. Every receive and send has a timeout.

use super::limits::{RECV_BUF, RECV_TIMEOUT, SNAPSHOT_DATAGRAMS, SNAPSHOT_TIMEOUT};
use super::parse::{IFADDRMSG, IFINFOMSG, NDMSG, RTM_GETADDR, RTM_GETLINK, RTM_GETNEIGH, RTM_GETROUTE, RTMSG};
use super::{Received, Source};
use crate::wifi::netlink::{NLM_F_DUMP, NLM_F_REQUEST, NLMSG_DONE, NLMSG_ERROR, NLMSG_HDRLEN, error_code, parse_messages};
use anyhow::{Context, Result, bail};
use nix::errno::Errno;
use nix::sys::socket::{MsgFlags, recv, send, setsockopt, sockopt};
use std::io;
use std::os::fd::AsRawFd;
use std::time::Duration;

/// `RTNLGRP_LINK`, `NEIGH`, `IPV4_IFADDR`, `IPV4_ROUTE`, `IPV6_IFADDR`, `IPV6_ROUTE`.
const GROUPS: [u32; 6] = [1, 3, 5, 7, 9, 11];
/// The dumps of a snapshot. Links come first (they give the interface indexes), then routes before
/// neighbours (they give the gateways).
const DUMPS: [(u16, usize); 4] = [(RTM_GETLINK, IFINFOMSG), (RTM_GETADDR, IFADDRMSG), (RTM_GETROUTE, RTMSG), (RTM_GETNEIGH, NDMSG)];

/// The subscribed socket.
pub struct Socket {
    events: netlink_sys::Socket,
    buf: Vec<u8>,
}

impl Socket {
    /// Joins the groups. Needs no permission.
    pub(super) fn open() -> Result<Self> {
        let events = bound(RECV_TIMEOUT)?;
        for group in GROUPS {
            events.add_membership(group).with_context(|| format!("cannot join rtnetlink group {group}"))?;
        }
        Ok(Self { events, buf: vec![0; RECV_BUF] })
    }
}

/// A `NETLINK_ROUTE` socket without a group. Each send and receive waits at most `timeout`.
pub(crate) fn bound(timeout: Duration) -> Result<netlink_sys::Socket> {
    let mut sock = netlink_sys::Socket::new(netlink_sys::protocols::NETLINK_ROUTE).context("cannot open rtnetlink socket")?;
    sock.bind_auto().context("cannot bind rtnetlink socket")?;
    let tv = nix::sys::time::TimeVal::new(timeout.as_secs().try_into().unwrap_or(i32::MAX.into()), timeout.subsec_micros().into());
    setsockopt(&sock, sockopt::ReceiveTimeout, &tv).map_err(io::Error::from).context("cannot set rtnetlink timeout")?;
    setsockopt(&sock, sockopt::SendTimeout, &tv).map_err(io::Error::from).context("cannot set rtnetlink timeout")?;
    Ok(sock)
}

/// One receive. `MSG_TRUNC` gives the real length of a datagram that did not fit.
fn read(sock: &netlink_sys::Socket, buf: &mut [u8]) -> Result<Received> {
    match recv(sock.as_raw_fd(), buf, MsgFlags::MSG_TRUNC) {
        Ok(n) => Ok(buf.get(..n).map_or(Received::Overrun, |d| Received::Datagram(d.to_vec()))),
        Err(Errno::EAGAIN | Errno::EINTR) => Ok(Received::Idle),
        Err(Errno::ENOBUFS) => Ok(Received::Overrun),
        Err(e) => Err(io::Error::from(e)).context("rtnetlink receive failed"),
    }
}

/// A dump request: the header and a zeroed body (all families, all interfaces).
fn dump_request(ty: u16, body: usize) -> Vec<u8> {
    let len = NLMSG_HDRLEN + body;
    let mut req = Vec::with_capacity(len);
    req.extend_from_slice(&u32::try_from(len).unwrap_or(u32::MAX).to_ne_bytes());
    req.extend_from_slice(&ty.to_ne_bytes());
    req.extend_from_slice(&(NLM_F_REQUEST | NLM_F_DUMP).to_ne_bytes());
    req.resize(len, 0);
    req
}

/// Sends one dump request and appends its reply datagrams to `out`.
fn dump(sock: &netlink_sys::Socket, buf: &mut [u8], (ty, body): (u16, usize), out: &mut Vec<Vec<u8>>) -> Result<()> {
    send(sock.as_raw_fd(), &dump_request(ty, body), MsgFlags::empty()).map_err(io::Error::from).context("rtnetlink send failed")?;
    for _ in 0..SNAPSHOT_DATAGRAMS {
        let Received::Datagram(reply) = read(sock, buf)? else { bail!("rtnetlink dump {ty}: no reply in time, or cut") };
        let msgs = parse_messages(&reply)?;
        if let Some(err) = msgs.iter().find(|m| m.ty == NLMSG_ERROR) {
            bail!("rtnetlink dump {ty} failed: error {}", error_code(err.payload)?);
        }
        let done = msgs.iter().any(|m| m.ty == NLMSG_DONE);
        out.push(reply);
        if done {
            return Ok(());
        }
    }
    bail!("rtnetlink dump {ty} does not end")
}

impl Source for Socket {
    fn receive(&mut self) -> Result<Received> {
        read(&self.events, &mut self.buf)
    }

    fn snapshot(&mut self) -> Result<Vec<Vec<u8>>> {
        let sock = bound(SNAPSHOT_TIMEOUT)?;
        let mut out = Vec::new();
        for request in DUMPS {
            dump(&sock, &mut self.buf, request, &mut out)?;
        }
        Ok(out)
    }

    fn now_ns(&self) -> u64 {
        crate::clock::mono_ns()
    }
}
