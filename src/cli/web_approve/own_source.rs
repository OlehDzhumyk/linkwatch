//! The address that a command connects from (task 0596). The service makes an address wait after 10
//! wrong tokens, also for the right one (`lw_web::token_guard`). Every client of a proxy on this
//! computer and most local programs come from 127.0.0.1, so their wrong tokens stopped the commands.
//! Linux gives this computer the whole of 127.0.0.0/8: a command draws an address there.

use lw_check::web_access::ANSWER_TIMEOUT;
use std::hash::{BuildHasher as _, RandomState};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};

/// One of about 16 million addresses. Never in 127.0.0.0/16, where programs have fixed addresses
/// (127.0.0.1, and 127.0.0.53 of the resolver).
fn draw() -> Ipv4Addr {
    let [a, b, c, ..] = RandomState::new().hash_one(0u8).to_ne_bytes();
    Ipv4Addr::new(127, a.max(1), b, c.clamp(1, 254))
}

/// A connection to the IPv4 address `to` from [`draw`]; the connect and each write end after
/// [`ANSWER_TIMEOUT`]. None: this way does not work here, so the caller connects as every program does.
/// The standard library cannot choose the address of a client, so tokio does it, on a thread of its
/// own: the caller can be on a thread of a runtime.
pub(super) fn connect(to: SocketAddr) -> Option<TcpStream> {
    let work = || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
        let s = runtime.block_on(async {
            let socket = tokio::net::TcpSocket::new_v4().ok()?;
            socket.bind((draw(), 0).into()).ok()?;
            let s = tokio::time::timeout(ANSWER_TIMEOUT, socket.connect(to)).await.ok()?.ok()?;
            s.into_std().ok()
        })?;
        s.set_nonblocking(false).ok()?;
        s.set_write_timeout(Some(ANSWER_TIMEOUT)).ok()?;
        Some(s)
    };
    std::thread::scope(|scope| scope.spawn(work).join().ok().flatten())
}
