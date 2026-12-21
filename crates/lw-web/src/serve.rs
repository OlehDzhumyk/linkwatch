//! The accept loop of the web listener (task 0499, task 0501): a connection limit, a share per
//! peer IP, a header timeout and a request body timeout. `axum::serve` has none of them.

use crate::limits;
use axum::Router;
use axum::body::{Body, Bytes, HttpBody};
use hyper::body::{Frame, SizeHint};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, watch};

/// Serves `app` on `listener` with at most [`limits::MAX_CONNECTIONS`] open connections, at most
/// [`limits::MAX_CONNECTIONS_PER_IP`] of one peer IP, the header timeout
/// [`limits::HEADER_READ_TIMEOUT`] and the body timeout [`limits::BODY_READ_TIMEOUT`].
/// The listener closes when `stop` is true (a new client gets "connection refused"); the function
/// returns when every connection has closed.
pub(crate) async fn serve_capped(mut listener: TcpListener, app: Router, mut stop: watch::Receiver<bool>) {
    let slots = Arc::new(tokio::sync::Semaphore::new(limits::MAX_CONNECTIONS));
    let peers = PeerCounts::default();
    loop {
        // axum's accept logs an accept error (EMFILE too) and tries again after 1 s.
        let (tcp, peer) = tokio::select! {
            c = axum::serve::Listener::accept(&mut listener) => c,
            _ = stop.wait_for(|v| *v) => break,
        };
        let Some(share) = peers.take(peer.ip()) else {
            tracing::debug!(%peer, "web: connection limit of one address reached, connection closed");
            continue;
        };
        match slots.clone().try_acquire_owned() {
            Ok(slot) => drop(tokio::spawn(serve_conn(tcp, peer, app.clone(), stop.clone(), Slot { _all: slot, _peer: share }))),
            Err(_) => tracing::debug!(%peer, "web: connection limit reached, connection closed"),
        }
    }
    // Review 0499 f2: no new client waits for an answer during the shutdown grace.
    drop(listener);
    let _ = slots.acquire_many(limits::MAX_CONNECTIONS as u32).await;
}

/// The place of one connection in both limits; dropped when the connection task ends.
struct Slot {
    _all: OwnedSemaphorePermit,
    _peer: PeerShare,
}

/// One HTTP/1.1 connection; `_slot` frees its places in the limits when it ends.
async fn serve_conn(tcp: TcpStream, peer: SocketAddr, app: Router, mut stop: watch::Receiver<bool>, _slot: Slot) {
    let local = tcp.local_addr().ok().map(|a| crate::caller::LocalAddr(a.ip()));
    let svc = hyper::service::service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
        req.extensions_mut().insert(axum::extract::ConnectInfo(peer));
        if let Some(local) = local {
            req.extensions_mut().insert(local);
        }
        let req = req.map(|b| Body::new(DeadlineBody::new(Body::new(b))));
        tower_service::Service::call(&mut app.clone(), req)
    });
    let conn = hyper::server::conn::http1::Builder::new()
        .timer(hyper_util::rt::TokioTimer::new())
        .header_read_timeout(limits::HEADER_READ_TIMEOUT)
        .serve_connection(hyper_util::rt::TokioIo::new(tcp), svc);
    let mut conn = std::pin::pin!(conn);
    tokio::select! {
        _ = conn.as_mut() => return,
        _ = stop.wait_for(|v| *v) => conn.as_mut().graceful_shutdown(),
    }
    let _ = conn.await;
}

/// Open connections per peer ([`share_key`]).
#[derive(Clone, Default)]
struct PeerCounts(Arc<Mutex<HashMap<IpAddr, usize>>>);

/// The peer of a share. An IPv4-mapped IPv6 address counts as its IPv4 address, so a dual-stack
/// listener does not give one host two shares. A native IPv6 address counts by its network of
/// [`limits::PEER_V6_PREFIX`] bits: one host can take many addresses of its /64.
fn share_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from(u128::from(v6) & (u128::MAX << (128 - limits::PEER_V6_PREFIX)))),
        v4 => v4,
    }
}

impl PeerCounts {
    /// A place for one more connection of `ip`; None when its peer has its full share open.
    fn take(&self, ip: IpAddr) -> Option<PeerShare> {
        let ip = share_key(ip);
        let mut m = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let n = m.entry(ip).or_default();
        if *n >= limits::MAX_CONNECTIONS_PER_IP {
            return None;
        }
        *n += 1;
        Some(PeerShare { counts: self.clone(), ip })
    }

    #[cfg(test)]
    fn open(&self, ip: IpAddr) -> usize {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(&share_key(ip)).copied().unwrap_or(0)
    }
}

/// One connection of one peer IP; drop gives the place back (the entry goes at zero, so the table
/// holds only peers with an open connection).
struct PeerShare {
    counts: PeerCounts,
    ip: IpAddr,
}

impl Drop for PeerShare {
    fn drop(&mut self) {
        let mut m = self.counts.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = m.get_mut(&self.ip) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                m.remove(&self.ip);
            }
        }
    }
}

/// A request body that fails when it is not complete within [`limits::BODY_READ_TIMEOUT`] after
/// the header (review 0499 f1: hyper http1 has no body timeout). The extractor then answers 400,
/// and hyper closes the connection because the body is not read to its end. Only the request is
/// timed: the response (a live stream) is not.
struct DeadlineBody {
    inner: Body,
    deadline: Pin<Box<tokio::time::Sleep>>,
}

impl DeadlineBody {
    fn new(inner: Body) -> Self {
        Self { inner, deadline: Box::pin(tokio::time::sleep(limits::BODY_READ_TIMEOUT)) }
    }
}

impl HttpBody for DeadlineBody {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        let this = self.get_mut();
        if let Poll::Ready(frame) = Pin::new(&mut this.inner).poll_frame(cx) {
            return Poll::Ready(frame);
        }
        if this.deadline.as_mut().poll(cx).is_ready() {
            let e = std::io::Error::new(std::io::ErrorKind::TimedOut, "web: request body not complete in time");
            return Poll::Ready(Some(Err(axum::Error::new(e))));
        }
        Poll::Pending
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mapped_ipv6_peer_shares_the_count_of_its_ipv4() {
        let peers = PeerCounts::default();
        let v4: IpAddr = "192.0.2.7".parse().unwrap();
        let mapped: IpAddr = "::ffff:192.0.2.7".parse().unwrap();
        let other: IpAddr = "192.0.2.8".parse().unwrap();
        let mut held: Vec<PeerShare> = (0..limits::MAX_CONNECTIONS_PER_IP - 1).map(|_| peers.take(v4).unwrap()).collect();
        held.push(peers.take(mapped).unwrap());
        assert!(peers.take(v4).is_none(), "the IPv4 peer is over its share");
        assert!(peers.take(mapped).is_none(), "the mapped IPv6 form is the same peer");
        assert!(peers.take(other).is_some(), "another peer has its own share");
        drop(held.pop());
        assert_eq!(peers.open(v4), limits::MAX_CONNECTIONS_PER_IP - 1, "a closed connection gives its place back");
        held.clear();
        assert_eq!(peers.open(v4), 0);
        assert!(peers.0.lock().unwrap().is_empty(), "no entry stays for a peer with no connection");
    }

    /// Review 0501 f1: one host can take many addresses of its /64 (SLAAC temporary addresses), so
    /// a native IPv6 peer counts by its /64. Two owner devices in one /64 still fit: each browser
    /// opens at most 6 connections, and one of them also holds every live stream.
    #[test]
    fn an_ipv6_peer_counts_by_its_64() {
        let peers = PeerCounts::default();
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let laptop: Vec<PeerShare> = (0..6 + crate::MAX_SSE).filter_map(|_| peers.take(ip("2001:db8:0:1::a"))).collect();
        let phone: Vec<PeerShare> = (0..6).filter_map(|_| peers.take(ip("2001:db8:0:1::b"))).collect();
        assert_eq!((laptop.len(), phone.len()), (6 + crate::MAX_SSE, 6), "two browsers of one /64 do not fit in its share");
        let rest = limits::MAX_CONNECTIONS_PER_IP - laptop.len() - phone.len();
        let temp: Vec<PeerShare> = (0..rest).filter_map(|i| peers.take(ip(&format!("2001:db8:0:1::{:x}", 0x100 + i)))).collect();
        assert_eq!(temp.len(), rest);
        assert!(peers.take(ip("2001:db8:0:1:ffff::1")).is_none(), "a new address of the same /64 gets a second share");
        assert!(peers.take(ip("2001:db8:0:2::a")).is_some(), "another /64 has its own share");
        assert!(peers.take(ip("::ffff:192.0.2.7")).is_some(), "an IPv4-mapped peer is not in an IPv6 /64");
        drop((laptop, phone, temp));
        assert!(peers.0.lock().unwrap().is_empty(), "no entry stays for a /64 with no connection");
    }
}
