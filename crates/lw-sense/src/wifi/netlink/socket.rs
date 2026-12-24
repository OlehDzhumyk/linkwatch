//! The `NETLINK_GENERIC` socket. The file for the other systems is `socket_other.rs`: keep the same
//! signatures there.

use super::{
    BadReply, CTRL_ATTR_FAMILY_ID, CTRL_ATTR_FAMILY_NAME, CTRL_ATTR_MCAST_GROUPS, CTRL_CMD_GETFAMILY, GENL_HDRLEN, GENL_ID_CTRL,
    MsgBuilder, NLM_F_ACK, NLM_F_DUMP, NLM_F_MULTI, NLM_F_REQUEST, NLMSG_DONE, NLMSG_ERROR, NLMSG_NOOP, NoAnswer, error_code, find,
    parse_attrs, parse_mcast_groups, parse_messages,
};
use crate::rtnl_events::Received;
use anyhow::{Context, Result, anyhow, bail};
use std::io;
use std::os::fd::AsRawFd;
use std::time::Duration;

const RECV_BUF: usize = 64 * 1024;
/// Upper bound on messages per request, so a broken kernel stream cannot loop forever.
const MAX_MSGS: usize = 100_000;

/// Blocking NETLINK_GENERIC socket with send and receive timeouts.
#[derive(Debug)]
pub struct GenlSocket {
    sock: netlink_sys::Socket,
    seq: u32,
    buf: Vec<u8>,
}

impl GenlSocket {
    pub fn open(timeout: Duration) -> Result<Self> {
        let sock = open_socket_with_timeout(None, timeout, true)?;
        Ok(Self { sock, seq: 1, buf: vec![0u8; RECV_BUF] })
    }

    /// Opens a generic netlink socket subscribed to multicast group `group_id` (supports any group ID via NETLINK_ADD_MEMBERSHIP).
    pub fn open_multicast(group_id: u32, timeout: Duration) -> Result<Self> {
        let sock = open_socket_with_timeout(Some(group_id), timeout, false)?;
        Ok(Self { sock, seq: 1, buf: vec![0u8; RECV_BUF] })
    }

    pub fn next_seq(&mut self) -> u32 {
        self.seq = self.seq.wrapping_add(1).max(1);
        self.seq
    }

    /// Receives one netlink datagram of a multicast group.
    pub fn recv_datagram(&mut self) -> Result<Received> {
        use nix::sys::socket::{MsgFlags, recv};
        loop {
            let got = recv(self.sock.as_raw_fd(), &mut self.buf, MsgFlags::MSG_TRUNC);
            if got != Err(nix::errno::Errno::EINTR) {
                return received(got, &self.buf);
            }
        }
    }

    /// Sends `req` (built with sequence `seq`) and collects the payloads of
    /// all reply messages until ACK or NLMSG_DONE. Kernel errors are returned
    /// as `io::Error` inside the anyhow chain (downcast to inspect errno). An error after the send
    /// that is not from the kernel has the mark [`NoAnswer`].
    pub fn request(&mut self, req: &[u8], seq: u32) -> Result<Vec<Vec<u8>>> {
        use nix::sys::socket::{MsgFlags, send};
        send(self.sock.as_raw_fd(), req, MsgFlags::empty()).map_err(io::Error::from).context("netlink send failed")?;
        Ok(self.replies(req, seq).context(NoAnswer)??)
    }

    /// The replies to `req`. Inner error: the error code that the kernel sent.
    fn replies(&mut self, req: &[u8], seq: u32) -> Result<io::Result<Vec<Vec<u8>>>> {
        use nix::sys::socket::{MsgFlags, recv};
        let dump = req.get(6..8).is_some_and(|f| u16::from_ne_bytes([f[0], f[1]]) & NLM_F_DUMP != 0);
        let mut out = Vec::new();
        let mut seen = 0usize;
        loop {
            // MSG_TRUNC makes recv return the real datagram size.
            let n = match recv(self.sock.as_raw_fd(), &mut self.buf, MsgFlags::MSG_TRUNC) {
                Ok(n) => n,
                Err(nix::errno::Errno::EINTR) => continue,
                Err(nix::errno::Errno::EAGAIN) => bail!("netlink reply timed out"),
                Err(e) => return Err(io::Error::from(e)).context("netlink recv failed"),
            };
            if n > self.buf.len() {
                bail!(BadReply(format!("cut: {n} of at most {} bytes", self.buf.len())));
            }
            for m in parse_messages(&self.buf[..n]).map_err(BadReply::of)? {
                seen += 1;
                if seen > MAX_MSGS {
                    bail!(BadReply("too many messages".into()));
                }
                if m.seq != seq {
                    continue; // stale reply of an earlier, timed-out request
                }
                match m.ty {
                    NLMSG_NOOP => {}
                    NLMSG_ERROR => {
                        let code = error_code(m.payload).map_err(BadReply::of)?;
                        if code == 0 {
                            return Ok(Ok(out));
                        }
                        return Ok(Err(io::Error::from_raw_os_error(code.saturating_neg())));
                    }
                    NLMSG_DONE => return Ok(Ok(out)),
                    _ => {
                        out.push(m.payload.to_vec());
                        if !dump && m.flags & NLM_F_MULTI == 0 && req_wants_no_ack(req) {
                            return Ok(Ok(out));
                        }
                    }
                }
            }
        }
    }

    /// Resolves a generic-netlink family name to its id and multicast groups.
    pub fn family_info(&mut self, name: &str) -> Result<(u16, Vec<(String, u32)>)> {
        let seq = self.next_seq();
        let req = MsgBuilder::new(GENL_ID_CTRL, NLM_F_REQUEST | NLM_F_ACK, seq, CTRL_CMD_GETFAMILY, 1)
            .attr_str(CTRL_ATTR_FAMILY_NAME, name)
            .finish();
        let replies = self.request(&req, seq).with_context(|| format!("generic netlink family {name:?} not found"))?;
        let mut id = None;
        let mut groups = Vec::new();
        for p in &replies {
            let attrs = parse_attrs(p.get(GENL_HDRLEN..).unwrap_or_default())?;
            if let Some(fid) = find(&attrs, CTRL_ATTR_FAMILY_ID).and_then(|a| a.u16()) {
                id = Some(fid);
            }
            if let Some(mg) = find(&attrs, CTRL_ATTR_MCAST_GROUPS) {
                groups.extend(parse_mcast_groups(mg.data)?);
            }
        }
        let id = id.ok_or_else(|| anyhow!("generic netlink family {name:?}: no id in reply"))?;
        Ok((id, groups))
    }

    /// Resolves a generic-netlink family name to its id.
    pub fn family_id(&mut self, name: &str) -> Result<u16> {
        self.family_info(name).map(|(id, _)| id)
    }
}

/// What one receive of a multicast group gave.
fn received(got: nix::Result<usize>, buf: &[u8]) -> Result<Received> {
    use nix::errno::Errno;
    match got {
        Ok(n) => match buf.get(..n) {
            Some(d) => Ok(Received::Datagram(d.to_vec())),
            None => {
                tracing::warn!("netlink multicast datagram cut ({n} > {} bytes), continuing", buf.len());
                Ok(Received::Overrun)
            }
        },
        Err(Errno::EAGAIN) => Ok(Received::Idle),
        Err(Errno::ENOBUFS) => {
            tracing::warn!("netlink multicast buffer overrun (ENOBUFS), continuing");
            Ok(Received::Overrun)
        }
        Err(e) => Err(io::Error::from(e)).context("netlink recv failed"),
    }
}

fn open_socket_with_timeout(group_id: Option<u32>, timeout: Duration, set_send_timeout: bool) -> Result<netlink_sys::Socket> {
    use nix::sys::socket::{setsockopt, sockopt};
    let mut sock = netlink_sys::Socket::new(netlink_sys::protocols::NETLINK_GENERIC).context("cannot open netlink socket")?;
    sock.bind_auto().context("cannot bind netlink socket")?;
    if let Some(id) = group_id {
        sock.add_membership(id).with_context(|| format!("cannot subscribe to netlink multicast group {id}"))?;
    }
    let tv = nix::sys::time::TimeVal::new(timeout.as_secs().try_into().unwrap_or(i32::MAX.into()), timeout.subsec_micros().into());
    setsockopt(&sock, sockopt::ReceiveTimeout, &tv).map_err(io::Error::from).context("cannot set netlink timeout")?;
    if set_send_timeout {
        setsockopt(&sock, sockopt::SendTimeout, &tv).map_err(io::Error::from).context("cannot set netlink timeout")?;
    }
    Ok(sock)
}

fn req_wants_no_ack(req: &[u8]) -> bool {
    req.get(6..8).is_some_and(|f| u16::from_ne_bytes([f[0], f[1]]) & NLM_F_ACK == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nix::errno::Errno;

    /// Task 0649 (H2): lost messages are not "nothing arrived".
    #[test]
    fn an_overrun_and_a_cut_datagram_are_not_idle() {
        let buf = [1, 2, 3, 4];
        assert_eq!(received(Ok(3), &buf).unwrap(), Received::Datagram(vec![1, 2, 3]));
        assert_eq!(received(Err(Errno::EAGAIN), &buf).unwrap(), Received::Idle);
        assert_eq!(received(Err(Errno::ENOBUFS), &buf).unwrap(), Received::Overrun);
        assert_eq!(received(Ok(5), &buf).unwrap(), Received::Overrun);
        assert!(received(Err(Errno::EBADF), &buf).is_err());
    }

    /// Review 0667 f13, with a real answer of the kernel: the controller family is always there, and its
    /// answer does not fit in 64 bytes.
    #[test]
    fn a_cut_reply_of_the_kernel_is_a_bad_reply() {
        let mut sock = GenlSocket::open(Duration::from_secs(2)).unwrap();
        sock.family_id("nlctrl").expect("the whole answer");
        sock.buf.truncate(64);
        let e = sock.family_id("nlctrl").unwrap_err();
        assert!(e.is::<BadReply>() && e.is::<NoAnswer>(), "{e:#}");
    }

    #[test]
    fn a_reply_that_does_not_come_is_no_bad_reply() {
        let mut sock = GenlSocket::open(Duration::from_millis(20)).unwrap();
        // A message without the request flag gets no answer.
        let seq = sock.next_seq();
        let e = sock.request(&MsgBuilder::new(GENL_ID_CTRL, 0, seq, CTRL_CMD_GETFAMILY, 1).finish(), seq).unwrap_err();
        assert!(!e.is::<BadReply>() && e.is::<NoAnswer>(), "{e:#}");
    }
}
