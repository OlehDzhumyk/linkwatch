//! The `NETLINK_GENERIC` socket. The file for the other systems is `socket_other.rs`: keep the same
//! signatures there.

use super::{
    CTRL_ATTR_FAMILY_ID, CTRL_ATTR_FAMILY_NAME, CTRL_ATTR_MCAST_GROUPS, CTRL_CMD_GETFAMILY, GENL_HDRLEN, GENL_ID_CTRL, MsgBuilder,
    NLM_F_ACK, NLM_F_DUMP, NLM_F_MULTI, NLM_F_REQUEST, NLMSG_DONE, NLMSG_ERROR, NLMSG_NOOP, NoAnswer, error_code, find, parse_attrs,
    parse_mcast_groups, parse_messages,
};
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

    /// Receives one netlink datagram, returning `Ok(None)` on receive timeout or ENOBUFS.
    pub fn recv_datagram(&mut self) -> Result<Option<Vec<u8>>> {
        use nix::sys::socket::{MsgFlags, recv};
        loop {
            match recv(self.sock.as_raw_fd(), &mut self.buf, MsgFlags::MSG_TRUNC) {
                Ok(n) => {
                    if n > self.buf.len() {
                        bail!("netlink datagram truncated ({n} > {} bytes)", self.buf.len());
                    }
                    return Ok(Some(self.buf[..n].to_vec()));
                }
                Err(nix::errno::Errno::EINTR) => continue,
                Err(nix::errno::Errno::EAGAIN) => return Ok(None),
                Err(nix::errno::Errno::ENOBUFS) => {
                    tracing::warn!("netlink multicast buffer overrun (ENOBUFS), continuing");
                    return Ok(None);
                }
                Err(e) => return Err(io::Error::from(e)).context("netlink recv failed"),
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
                bail!("netlink reply truncated ({n} > {} bytes)", self.buf.len());
            }
            for m in parse_messages(&self.buf[..n])? {
                seen += 1;
                if seen > MAX_MSGS {
                    bail!("netlink reply has too many messages");
                }
                if m.seq != seq {
                    continue; // stale reply of an earlier, timed-out request
                }
                match m.ty {
                    NLMSG_NOOP => {}
                    NLMSG_ERROR => {
                        let code = error_code(m.payload)?;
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
