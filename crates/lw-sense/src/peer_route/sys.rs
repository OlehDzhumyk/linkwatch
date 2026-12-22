//! The question to the kernel of Linux. The pair for the other systems is `sys_other.rs`.

use super::limits::ANSWER_TIMEOUT;
use nix::sys::socket::{MsgFlags, recv, send};
use std::os::fd::AsRawFd;

/// Larger than the one route message of an answer.
const ANSWER_BUF: usize = 8 * 1024;

/// Sends one request and gives the first datagram of the answer. None: an error, nothing in time, or an
/// answer that does not fit.
pub(super) fn ask(request: &[u8]) -> Option<Vec<u8>> {
    let sock = crate::rtnl_events::bound(ANSWER_TIMEOUT).ok()?;
    send(sock.as_raw_fd(), request, MsgFlags::empty()).ok()?;
    let mut buf = vec![0; ANSWER_BUF];
    // With MSG_TRUNC the length is the real one, so a cut answer is out of the buffer.
    let n = recv(sock.as_raw_fd(), &mut buf, MsgFlags::MSG_TRUNC).ok()?;
    buf.get(..n).map(<[u8]>::to_vec)
}

/// The name of the interface `index` now.
pub(super) fn name_of(index: u32) -> Option<String> {
    nix::net::if_::if_indextoname(index).ok()?.into_string().ok()
}
